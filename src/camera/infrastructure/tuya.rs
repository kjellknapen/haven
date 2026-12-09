use super::config::Config;
use reqwest::Client;
use rsa::{Pkcs1v15Encrypt, RsaPublicKey, pkcs8::DecodePublicKey};
use rumqttc::{AsyncClient, Event, EventLoop, Incoming, MqttOptions, Outgoing, QoS, Transport};
use serde_json::{Value, json};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use uuid::Uuid;

pub(in crate::camera) struct Signal {
    pub kind: String,
    pub value: String,
}

pub(in crate::camera) struct Tuya {
    mqtt: AsyncClient,
    events: EventLoop,
    uid: String,
    camera: String,
    session_id: String,
    info: Value,
}

impl Tuya {
    pub(in crate::camera) async fn connect(config: Config) -> Result<Self, String> {
        let http = Client::builder()
            .cookie_store(true)
            .timeout(Duration::from_secs(30))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| "Cannot initialize secure networking.")?;
        let token = request(
            &http,
            &config.host,
            "/api/login/token",
            json!({"countryCode":"EU","username":config.email,"isUid":false}),
        )
        .await?;
        let encrypted = encrypt_password(&config.password, &text(&token, "pbKey")?)?;
        let login = request(
        &http,
        &config.host,
        "/api/private/email/login",
        json!({"countryCode":"EU","email":config.email,"passwd":encrypted,"token":token["token"],"ifencrypt":1,"options":"{\"group\":1}"}),
    ).await?;
        let hub = request(&http, &config.host, "/api/jarvis/mqtt", Value::Null).await?;
        let uid = text(&hub, "msid")?;
        let broker = text(&login["domain"], "mobileMqttsUrl")?;
        validate_broker(&broker)?;
        let port = login["domain"]["mqttsPort"]
            .as_u64()
            .and_then(|value| u16::try_from(value).ok())
            .filter(|port| *port > 0)
            .ok_or("Invalid Tuya MQTT port.")?;
        let mut options = MqttOptions::new(format!("web_{uid}"), broker, port);
        options.set_credentials(format!("web_{uid}"), text(&hub, "password")?);
        options.set_transport(Transport::tls_with_default_config());
        options.set_keep_alive(Duration::from_secs(30));
        options.set_max_packet_size(65536, 65536);
        let (mqtt, mut events) = AsyncClient::new(options, 64);
        tokio::time::timeout(Duration::from_secs(30), async {
            loop {
                match events.poll().await.map_err(signaling_error)? {
                    Event::Incoming(Incoming::ConnAck(_)) => {
                        mqtt.subscribe(format!("/av/u/{uid}"), QoS::AtLeastOnce)
                            .await
                            .map_err(|_| "Cannot subscribe to Tuya camera signaling.")?;
                    }
                    Event::Incoming(Incoming::SubAck(ack)) => {
                        return if ack.return_codes.len() == 1
                            && matches!(
                                ack.return_codes[0],
                                rumqttc::SubscribeReasonCode::Success(_)
                            ) {
                            Ok(())
                        } else {
                            Err("Tuya refused the camera signaling subscription.")
                        };
                    }
                    _ => {}
                }
            }
        })
        .await
        .map_err(|_| "Tuya camera signaling timed out.")??;
        let info = request(
        &http,
        &config.host,
        "/api/jarvis/config",
        json!({"devId":config.cameras[0].id,"clientTraceId":Uuid::new_v4().simple().to_string()}),
    )
    .await?;
        validate_camera(&info)?;
        Ok(Self {
            mqtt,
            events,
            uid,
            camera: config.cameras[0].id.clone(),
            session_id: Uuid::new_v4().simple().to_string(),
            info,
        })
    }

    pub(in crate::camera) fn ice_servers(&self) -> Value {
        Value::Array(self.info["p2pConfig"]["ices"].as_array().unwrap().iter().map(|server| {
            let urls=server.get("urls").or_else(||server.get("url")).unwrap();
            json!({"urls": if urls.is_string() { json!([urls]) } else {urls.clone()}, "username": server["username"].as_str().unwrap_or(""), "credential": server.get("credential").or_else(||server.get("password")).and_then(Value::as_str).unwrap_or("")})
        }).collect())
    }

    pub(in crate::camera) async fn send(&self, kind: &str, value: &str) -> Result<(), String> {
        let valid = match kind {
            "offer" => value.starts_with("v=0") && value.len() <= 8192,
            "candidate" => {
                value.len() <= 2048
                    && (value.starts_with("candidate:") || value.starts_with("a=candidate:"))
            }
            _ => false,
        };
        if !valid {
            return Err("Invalid camera signal.".into());
        }
        let message = match kind {
            "offer" => {
                json!({"mode":"webrtc","sdp":value,"stream_type":0,"auth":self.info["auth"],"datachannel_enable":false,"token":self.info["p2pConfig"]["ices"]})
            }
            _ => json!({"mode":"webrtc","candidate":value}),
        };
        self.publish(kind, message, QoS::AtLeastOnce).await
    }

    async fn publish(&self, kind: &str, message: Value, qos: QoS) -> Result<(), String> {
        let packet = json!({"protocol":302,"pv":"2.2","t":SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs(),
            "data":{"header":{"type":kind,"from":self.uid,"to":self.camera,"sessionid":self.session_id,"moto_id":self.info["motoId"],"tid":""},"msg":message}});
        self.mqtt
            .publish(
                format!(
                    "/av/moto/{}/u/{}",
                    self.info["motoId"]
                        .as_str()
                        .ok_or("Missing camera route.")?,
                    self.camera
                ),
                qos,
                false,
                serde_json::to_vec(&packet).map_err(|_| "Cannot encode camera signal.")?,
            )
            .await
            .map_err(|_| "Cannot send camera signal.".into())
    }

    pub(in crate::camera) async fn next_signal(&mut self) -> Result<Signal, String> {
        loop {
            let event = self.events.poll().await.map_err(signaling_error)?;
            let Event::Incoming(Incoming::Publish(publish)) = event else {
                continue;
            };
            let Ok(frame) = serde_json::from_slice::<Value>(&publish.payload) else {
                continue;
            };
            if frame["data"]["header"]["sessionid"].as_str() != Some(self.session_id.as_str()) {
                continue;
            }
            let kind = frame["data"]["header"]["type"].as_str().unwrap_or("");
            let value = match kind {
                "answer" => frame["data"]["msg"]["sdp"].as_str(),
                "candidate" => frame["data"]["msg"]["candidate"].as_str(),
                "disconnect" => return Err("Camera ended the connection.".into()),
                _ => None,
            };
            if let Some(value) = value {
                if value.len() > 32768 {
                    return Err("Camera signal is too large.".into());
                }
                return Ok(Signal {
                    kind: kind.into(),
                    value: value.into(),
                });
            }
        }
    }

    pub(in crate::camera) async fn close(&mut self) {
        let _ = tokio::time::timeout(Duration::from_secs(1), async {
            self.publish("disconnect", json!({"mode":"webrtc"}), QoS::AtMostOnce)
                .await?;
            loop {
                match self.events.poll().await {
                    Ok(Event::Outgoing(Outgoing::Publish(0))) => return Ok::<(), String>(()),
                    Err(_) => return Err("Signaling already closed.".into()),
                    _ => {}
                }
            }
        })
        .await;
    }
}

pub(in crate::camera) async fn probe(config: Config) -> Result<(), String> {
    Tuya::connect(config).await.map(|_| ())
}

fn signaling_error(error: rumqttc::ConnectionError) -> &'static str {
    match error {
        rumqttc::ConnectionError::Tls(_) => "Tuya signaling TLS negotiation failed.",
        rumqttc::ConnectionError::ConnectionRefused(_) => "Tuya refused the signaling credentials.",
        rumqttc::ConnectionError::Io(_) => "Cannot reach Tuya camera signaling.",
        _ => "Tuya camera signaling failed.",
    }
}

fn validate_broker(broker: &str) -> Result<(), String> {
    if [".tuyaeu.com", ".tuya.com", ".tuyacn.com", ".tuyaus.com"]
        .iter()
        .any(|suffix| broker.ends_with(suffix))
    {
        Ok(())
    } else {
        Err("Unexpected Tuya MQTT host.".into())
    }
}

fn validate_camera(info: &Value) -> Result<(), String> {
    if info["supportsWebrtc"] != true {
        return Err("Camera does not advertise WebRTC support.".into());
    }
    text(info, "motoId")?;
    text(info, "auth")?;
    let ice = info["p2pConfig"]["ices"]
        .as_array()
        .filter(|servers| !servers.is_empty())
        .ok_or("Missing camera ICE configuration.")?;
    for server in ice {
        let urls = server.get("urls").or_else(|| server.get("url"));
        let valid = match urls {
            Some(Value::String(url)) => !url.is_empty(),
            Some(Value::Array(urls)) => {
                !urls.is_empty()
                    && urls
                        .iter()
                        .all(|url| url.as_str().is_some_and(|url| !url.is_empty()))
            }
            _ => false,
        };
        if !valid {
            return Err("Missing ICE server URL.".into());
        }
    }
    Ok(())
}

fn api_request(http: &Client, host: &str, path: &str, body: Value) -> reqwest::RequestBuilder {
    let request = http
        .post(format!("https://{host}{path}"))
        .header("Origin", format!("https://{host}"))
        .header("Content-Type", "application/json; charset=utf-8");
    if body.is_null() {
        request
    } else {
        request.json(&body)
    }
}

async fn request(http: &Client, host: &str, path: &str, body: Value) -> Result<Value, String> {
    let request = api_request(http, host, path, body);
    let response = request
        .send()
        .await
        .map_err(|_| "Cannot reach Tuya. Check the internet connection.")?;
    if !response.status().is_success() {
        return Err(format!(
            "Tuya {path} returned HTTP {}.",
            response.status().as_u16()
        ));
    }
    let data: Value = response
        .json()
        .await
        .map_err(|_| "Invalid Tuya response.")?;
    if data["success"] != true {
        return Err("Tuya request failed. Check account credentials and camera pairing.".into());
    }
    Ok(data["result"].clone())
}

fn text(value: &Value, key: &str) -> Result<String, String> {
    value[key]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| "Required Tuya session data is missing.".into())
}

fn encrypt_password(password: &str, encoded_key: &str) -> Result<String, String> {
    let wrapped = encoded_key
        .as_bytes()
        .chunks(64)
        .map(|part| std::str::from_utf8(part).map(str::to_owned))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "Invalid Tuya login key.")?
        .join("\n");
    let pem = format!("-----BEGIN PUBLIC KEY-----\n{wrapped}\n-----END PUBLIC KEY-----\n");
    let key = RsaPublicKey::from_public_key_pem(&pem).map_err(|_| "Invalid Tuya login key.")?;
    let hash = format!("{:x}", md5::compute(password.as_bytes()));
    let encrypted = key
        .encrypt(&mut rand::thread_rng(), Pkcs1v15Encrypt, hash.as_bytes())
        .map_err(|_| "Cannot encrypt Tuya login.")?;
    Ok(hex::encode(encrypted))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_empty_mqtt_requests_and_json_login_requests() {
        let http = Client::new();
        let empty = api_request(
            &http,
            "protect-eu.ismartlife.me",
            "/api/jarvis/mqtt",
            Value::Null,
        )
        .build()
        .unwrap();
        assert!(empty.body().is_none());
        assert_eq!(
            empty.headers()["origin"],
            "https://protect-eu.ismartlife.me"
        );
        let login = api_request(
            &http,
            "protect-eu.ismartlife.me",
            "/api/login/token",
            json!({"username":"example"}),
        )
        .build()
        .unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(login.body().unwrap().as_bytes().unwrap()).unwrap()["username"],
            "example"
        );
    }
    #[test]
    fn encrypts_the_password_digest_with_the_unwrapped_provider_key() {
        use rsa::{
            RsaPrivateKey,
            pkcs8::{EncodePublicKey, LineEnding},
        };
        let private = RsaPrivateKey::new(&mut rand::thread_rng(), 2048).unwrap();
        let pem = private
            .to_public_key()
            .to_public_key_pem(LineEnding::LF)
            .unwrap();
        let encoded = pem
            .lines()
            .filter(|line| !line.starts_with("---"))
            .collect::<String>();
        let encrypted = encrypt_password("example-password", &encoded).unwrap();
        let decrypted = private
            .decrypt(Pkcs1v15Encrypt, &hex::decode(encrypted).unwrap())
            .unwrap();
        assert_eq!(
            decrypted,
            format!("{:x}", md5::compute("example-password")).as_bytes()
        );
    }
    #[test]
    fn rejects_unexpected_brokers_and_missing_camera_configuration() {
        assert!(validate_broker("mqtt.example.tuyaeu.com").is_ok());
        for host in [
            "localhost",
            "tuyaeu.com.attacker.example",
            "evil.tuyaeu.com/path",
        ] {
            assert!(validate_broker(host).is_err());
        }
        assert!(validate_camera(&json!({"supportsWebrtc":false})).is_err());
        assert!(validate_camera(&json!({"supportsWebrtc":true,"p2pConfig":{"ices":[]}})).is_err());
        assert!(validate_camera(&json!({"supportsWebrtc":true,"motoId":"route","auth":"temporary","p2pConfig":{"ices":[{"urls":["stun:example.com"]}]}})).is_ok());
        assert!(validate_camera(&json!({"supportsWebrtc":true,"motoId":"route","auth":"temporary","p2pConfig":{"ices":[{}]}})).is_err());
    }
}
