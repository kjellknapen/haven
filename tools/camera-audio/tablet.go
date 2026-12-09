package main

import (
	"bufio"
	"context"
	"crypto/rand"
	"encoding/base64"
	"encoding/binary"
	"encoding/hex"
	"errors"
	"fmt"
	"io"
	"net"
	"net/url"
	"os"
	"os/signal"
	"strconv"
	"strings"
	"sync"
	"syscall"
	"time"

	tuyalan "github.com/luukvisser/tuya-lan"
)

type tabletOutput struct {
	mu sync.Mutex
	w  io.Writer
}

func (o *tabletOutput) packet(kind byte, data []byte) error {
	o.mu.Lock()
	defer o.mu.Unlock()
	header := [5]byte{kind}
	binary.BigEndian.PutUint32(header[1:], uint32(len(data)))
	if _, err := o.w.Write(header[:]); err != nil {
		return err
	}
	_, err := o.w.Write(data)
	return err
}

type tabletRelay struct {
	mu                   sync.Mutex
	listener             net.Listener
	token                string
	output               *tabletOutput
	sps, pps             []byte
	lastVideo, lastAudio time.Time
	client               *tabletRTSP
	started              time.Time
	lastPTS              uint64
	rtpTime              uint32
}

func newTabletRelay(out io.Writer) (*tabletRelay, error) {
	l, err := net.Listen("tcp4", "127.0.0.1:0")
	if err != nil {
		return nil, errors.New("cannot start private tablet video transport")
	}
	var token [16]byte
	if _, err = rand.Read(token[:]); err != nil {
		l.Close()
		return nil, err
	}
	return &tabletRelay{listener: l, token: hex.EncodeToString(token[:]), output: &tabletOutput{w: out}, started: time.Now()}, nil
}

func (r *tabletRelay) location() string {
	return "rtsp://" + r.listener.Addr().String() + "/" + r.token
}

func (r *tabletRelay) close() {
	r.listener.Close()
	r.mu.Lock()
	defer r.mu.Unlock()
	if r.client != nil {
		r.client.conn.Close()
	}
}

func (r *tabletRelay) video(f *tuyalan.VideoFrame) {
	if len(f.NAL) == 0 || len(f.NAL) > 65500 {
		return
	}
	r.mu.Lock()
	defer r.mu.Unlock()
	r.lastVideo = time.Now()
	switch f.NAL[0] & 31 {
	case 7:
		r.sps = append(r.sps[:0], f.NAL...)
	case 8:
		r.pps = append(r.pps[:0], f.NAL...)
	}
	if r.lastPTS != f.Timestamp {
		r.lastPTS = f.Timestamp
		r.rtpTime = uint32(time.Since(r.started).Microseconds() * 90 / 1000)
	}
	if r.client != nil {
		r.client.video(f.NAL, r.rtpTime)
	}
}

func (r *tabletRelay) audio(f *tuyalan.AudioFrame) {
	if f.SampleRate < 8000 || f.SampleRate > 48000 || f.Channels != 1 || len(f.Samples) > 65536 || len(f.Samples)%2 != 0 {
		return
	}
	r.mu.Lock()
	r.lastAudio = time.Now()
	r.mu.Unlock()
	data := make([]byte, 6+len(f.Samples))
	binary.BigEndian.PutUint32(data, uint32(f.SampleRate))
	binary.BigEndian.PutUint16(data[4:], uint16(f.Channels))
	copy(data[6:], f.Samples)
	_ = r.output.packet(2, data)
}

func (r *tabletRelay) status() error {
	r.mu.Lock()
	data := []byte{0, 0}
	if time.Since(r.lastVideo) < 5*time.Second {
		data[0] = 1
	}
	if time.Since(r.lastAudio) < 3*time.Second {
		data[1] = 1
	}
	r.mu.Unlock()
	return r.output.packet(3, data)
}

func (r *tabletRelay) videoStale(connectedAt time.Time) bool {
	r.mu.Lock()
	defer r.mu.Unlock()
	return time.Since(connectedAt) > 15*time.Second && time.Since(r.lastVideo) > 15*time.Second
}

func (r *tabletRelay) serve(ctx context.Context) {
	gate := make(chan struct{}, 2)
	for {
		conn, err := r.listener.Accept()
		if err != nil {
			return
		}
		select {
		case gate <- struct{}{}:
			go func() {
				defer func() { <-gate }()
				c := &tabletRTSP{conn: conn, relay: r, session: r.token, ssrc: 0x48415645}
				c.serve(ctx)
			}()
		default:
			conn.Close()
		}
	}
}

type tabletRTSP struct {
	mu         sync.Mutex
	conn       net.Conn
	relay      *tabletRelay
	session    string
	rtp, rtcp  *net.UDPConn
	clientPort int
	tcp        bool
	playing    bool
	sequence   uint16
	ssrc       uint32
	packets    uint32
	octets     uint32
	lastReport time.Time
}

func rtspRequest(reader *bufio.Reader) (string, string, map[string]string, error) {
	for {
		first, err := reader.Peek(1)
		if err != nil {
			return "", "", nil, err
		}
		if first[0] != '$' {
			break
		}
		var header [4]byte
		if _, err = io.ReadFull(reader, header[:]); err != nil || binary.BigEndian.Uint16(header[2:]) > 4096 {
			return "", "", nil, errors.New("invalid interleaved control packet")
		}
		if _, err = io.CopyN(io.Discard, reader, int64(binary.BigEndian.Uint16(header[2:]))); err != nil {
			return "", "", nil, err
		}
	}
	line, err := reader.ReadSlice('\n')
	if err != nil {
		return "", "", nil, err
	}
	parts := strings.Fields(string(line))
	if len(parts) != 3 || parts[2] != "RTSP/1.0" {
		return "", "", nil, errors.New("invalid RTSP request")
	}
	headers := make(map[string]string)
	for total := len(line); total < 16384; {
		line, err = reader.ReadSlice('\n')
		if err != nil {
			return "", "", nil, err
		}
		total += len(line)
		if strings.TrimSpace(string(line)) == "" {
			if n := headers["content-length"]; n != "" && n != "0" {
				return "", "", nil, errors.New("unexpected RTSP request body")
			}
			return parts[0], parts[1], headers, nil
		}
		key, value, ok := strings.Cut(strings.TrimSpace(string(line)), ":")
		if !ok {
			return "", "", nil, errors.New("invalid RTSP header")
		}
		headers[strings.ToLower(key)] = strings.TrimSpace(value)
	}
	return "", "", nil, errors.New("RTSP headers exceed limit")
}

func (c *tabletRTSP) reply(seq string, code int, headers, body string) error {
	c.mu.Lock()
	defer c.mu.Unlock()
	c.conn.SetWriteDeadline(time.Now().Add(time.Second))
	_, err := fmt.Fprintf(c.conn, "RTSP/1.0 %d Response\r\nCSeq: %s\r\n%sContent-Length: %d\r\n\r\n%s", code, seq, headers, len(body), body)
	return err
}

func (c *tabletRTSP) setup(value string) (string, error) {
	if strings.HasPrefix(value, "RTP/AVP/TCP") && strings.Contains(value, "interleaved=0-1") {
		c.tcp = true
		return "RTP/AVP/TCP;unicast;interleaved=0-1", nil
	}
	for _, part := range strings.Split(value, ";") {
		if !strings.HasPrefix(part, "client_port=") {
			continue
		}
		a, b, ok := strings.Cut(strings.TrimPrefix(part, "client_port="), "-")
		port, e1 := strconv.Atoi(a)
		end, e2 := strconv.Atoi(b)
		if !ok || e1 != nil || e2 != nil || port < 1024 || port > 65534 || end != port+1 {
			break
		}
		for i := 0; i < 32; i++ {
			rtp, err := net.ListenUDP("udp4", &net.UDPAddr{IP: net.IPv4(127, 0, 0, 1)})
			if err != nil {
				return "", err
			}
			serverPort := rtp.LocalAddr().(*net.UDPAddr).Port
			if serverPort%2 != 0 || serverPort >= 65535 {
				rtp.Close()
				continue
			}
			rtcp, err := net.ListenUDP("udp4", &net.UDPAddr{IP: net.IPv4(127, 0, 0, 1), Port: serverPort + 1})
			if err != nil {
				rtp.Close()
				continue
			}
			c.rtp, c.rtcp, c.clientPort = rtp, rtcp, port
			return fmt.Sprintf("RTP/AVP/UDP;unicast;client_port=%d-%d;server_port=%d-%d", port, end, serverPort, serverPort+1), nil
		}
	}
	return "", errors.New("unsupported private RTSP transport")
}

func (c *tabletRTSP) serve(ctx context.Context) {
	defer func() {
		c.relay.mu.Lock()
		if c.relay.client == c {
			c.relay.client = nil
		}
		c.relay.mu.Unlock()
		c.conn.Close()
		if c.rtp != nil {
			c.rtp.Close()
			c.rtcp.Close()
		}
	}()
	reader := bufio.NewReaderSize(c.conn, 4096)
	for ctx.Err() == nil {
		c.conn.SetReadDeadline(time.Now().Add(60 * time.Second))
		method, target, headers, err := rtspRequest(reader)
		seq := headers["cseq"]
		if _, e := strconv.ParseUint(seq, 10, 32); err != nil || e != nil {
			return
		}
		parsed, err := url.Parse(target)
		if method != "OPTIONS" && (err != nil || (parsed.Path != "/"+c.session && parsed.Path != "/"+c.session+"/trackID=0")) {
			_ = c.reply(seq, 404, "", "")
			return
		}
		extra, body, code := "", "", 200
		switch method {
		case "OPTIONS":
			extra = "Public: OPTIONS, DESCRIBE, SETUP, PLAY, GET_PARAMETER, TEARDOWN\r\n"
		case "DESCRIBE":
			for i := 0; i < 100; i++ {
				c.relay.mu.Lock()
				sps, pps := append([]byte{}, c.relay.sps...), append([]byte{}, c.relay.pps...)
				c.relay.mu.Unlock()
				if len(sps) >= 4 && len(pps) > 0 {
					body = fmt.Sprintf("v=0\r\no=- 1 1 IN IP4 127.0.0.1\r\ns=Haven\r\nc=IN IP4 127.0.0.1\r\nt=0 0\r\na=control:*\r\nm=video 0 RTP/AVP 96\r\na=rtpmap:96 H264/90000\r\na=fmtp:96 packetization-mode=1;profile-level-id=%x;sprop-parameter-sets=%s,%s\r\na=control:trackID=0\r\n", sps[1:4], base64.StdEncoding.EncodeToString(sps), base64.StdEncoding.EncodeToString(pps))
					break
				}
				select {
				case <-ctx.Done():
					return
				case <-time.After(100 * time.Millisecond):
				}
			}
			if body == "" {
				code = 503
			}
			extra = "Content-Type: application/sdp\r\nContent-Base: " + c.relay.location() + "/\r\n"
		case "SETUP":
			if c.rtp != nil || c.tcp {
				return
			}
			transport, e := c.setup(headers["transport"])
			if e != nil {
				code = 461
			} else {
				extra = "Transport: " + transport + ";ssrc=48415645\r\nSession: " + c.session + ";timeout=60\r\n"
			}
		case "PLAY":
			if c.rtp == nil && !c.tcp {
				code = 455
			} else {
				extra = "Session: " + c.session + "\r\nRange: npt=0.000-\r\n"
			}
		case "GET_PARAMETER", "TEARDOWN":
			extra = "Session: " + c.session + "\r\n"
		default:
			code = 405
		}
		if c.reply(seq, code, extra, body) != nil || method == "TEARDOWN" {
			return
		}
		if method == "PLAY" && code == 200 {
			c.relay.mu.Lock()
			if old := c.relay.client; old != nil && old != c {
				old.conn.Close()
			}
			c.playing = true
			c.relay.client = c
			c.relay.mu.Unlock()
		}
	}
}

func (c *tabletRTSP) send(channel byte, data []byte) {
	if c.tcp {
		c.mu.Lock()
		defer c.mu.Unlock()
		c.conn.SetWriteDeadline(time.Now().Add(250 * time.Millisecond))
		header := []byte{'$', channel, byte(len(data) >> 8), byte(len(data))}
		_, _ = c.conn.Write(append(header, data...))
		return
	}
	socket, port := c.rtp, c.clientPort
	if channel == 1 {
		socket, port = c.rtcp, port+1
	}
	if socket != nil {
		_, _ = socket.WriteToUDP(data, &net.UDPAddr{IP: net.IPv4(127, 0, 0, 1), Port: port})
	}
}

func (c *tabletRTSP) video(nal []byte, timestamp uint32) {
	if !c.playing {
		return
	}
	marker := (nal[0]&31 == 1 || nal[0]&31 == 5) || (nal[0]&31 == 28 && len(nal) > 1 && nal[1]&64 != 0)
	packet := make([]byte, 12+len(nal))
	packet[0], packet[1] = 0x80, 96
	if marker {
		packet[1] |= 128
	}
	binary.BigEndian.PutUint16(packet[2:], c.sequence)
	binary.BigEndian.PutUint32(packet[4:], timestamp)
	binary.BigEndian.PutUint32(packet[8:], c.ssrc)
	copy(packet[12:], nal)
	c.sequence++
	c.packets++
	c.octets += uint32(len(nal))
	c.send(0, packet)
	if time.Since(c.lastReport) > time.Second {
		c.lastReport = time.Now()
		report := make([]byte, 28)
		report[0], report[1], report[3] = 0x80, 200, 6
		binary.BigEndian.PutUint32(report[4:], c.ssrc)
		binary.BigEndian.PutUint32(report[8:], uint32(c.lastReport.Unix()+2208988800))
		binary.BigEndian.PutUint32(report[12:], uint32(uint64(c.lastReport.Nanosecond())<<32/1000000000))
		binary.BigEndian.PutUint32(report[16:], timestamp)
		binary.BigEndian.PutUint32(report[20:], c.packets)
		binary.BigEndian.PutUint32(report[24:], c.octets)
		c.send(1, report)
	}
}

func runTablet() error {
	c, err := readConfig(os.Stdin)
	if err != nil {
		return err
	}
	ctx, cancel := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer cancel()
	go func() { _, _ = io.Copy(io.Discard, os.Stdin); cancel() }()
	relay, err := newTabletRelay(os.Stdout)
	if err != nil {
		return err
	}
	defer relay.close()
	go relay.serve(ctx)
	if relay.output.packet(1, []byte(relay.location())) != nil {
		return errors.New("tablet host disconnected")
	}
	for ctx.Err() == nil {
		ended := make(chan error, 1)
		client := tuyalan.NewClient(c.DeviceID, c.LocalKey, c.Password, c.UID, []string{c.Address}, []tuyalan.Version{tuyalan.V34}, relay.video, relay.audio)
		client.OnError = func(e error) {
			select {
			case ended <- e:
			default:
			}
		}
		start, stop := context.WithTimeout(ctx, 45*time.Second)
		err = client.Start(start)
		stop()
		if err == nil {
			connectedAt := time.Now()
			ticker := time.NewTicker(time.Second)
		connected:
			for {
				select {
				case <-ctx.Done():
					break connected
				case <-ended:
					break connected
				case <-ticker.C:
					if relay.status() != nil {
						cancel()
						break connected
					}
					if relay.videoStale(connectedAt) {
						break connected
					}
				}
			}
			ticker.Stop()
		}
		client.Close()
		_ = relay.output.packet(3, []byte{0, 0})
		select {
		case <-ctx.Done():
		case <-time.After(2 * time.Second):
		}
	}
	return nil
}
