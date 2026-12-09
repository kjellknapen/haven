package main

import (
	"bufio"
	"bytes"
	"context"
	"encoding/binary"
	"io"
	"net"
	"strings"
	"testing"
	"time"

	tuyalan "github.com/luukvisser/tuya-lan"
)

func TestTabletTransportIsPrivateAndRequiresTheRandomPath(t *testing.T) {
	relay, err := newTabletRelay(io.Discard)
	if err != nil {
		t.Fatal(err)
	}
	defer relay.close()
	host, _, _ := net.SplitHostPort(relay.listener.Addr().String())
	if host != "127.0.0.1" || len(relay.token) != 32 {
		t.Fatal("video transport must remain private")
	}
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	go relay.serve(ctx)
	conn, err := net.Dial("tcp4", relay.listener.Addr().String())
	if err != nil {
		t.Fatal(err)
	}
	defer conn.Close()
	conn.SetDeadline(time.Now().Add(time.Second))
	_, _ = io.WriteString(conn, "DESCRIBE rtsp://127.0.0.1/wrong-path RTSP/1.0\r\nCSeq: 1\r\n\r\n")
	response, err := bufio.NewReader(conn).ReadString('\n')
	if err != nil || !strings.Contains(response, "404") {
		t.Fatalf("unmatched path accepted: %q, %v", response, err)
	}
}

func TestTabletRejectsOversizedRequestsAndUnexpectedBodies(t *testing.T) {
	for _, request := range []string{
		strings.Repeat("x", 5000),
		"GET_PARAMETER rtsp://127.0.0.1/token RTSP/1.0\r\nContent-Length: 1000000\r\n\r\n",
		"PLAY rtsp://127.0.0.1/token HTTP/1.1\r\n\r\n",
	} {
		if _, _, _, err := rtspRequest(bufio.NewReaderSize(strings.NewReader(request), 4096)); err == nil {
			t.Fatal("invalid request accepted")
		}
	}
	client := &tabletRTSP{}
	for _, transport := range []string{"RTP/AVP;unicast;client_port=1-2", "RTP/AVP;unicast;client_port=65000-2", "RTP/AVP;multicast"} {
		if _, err := client.setup(transport); err == nil {
			t.Fatal("invalid transport accepted")
		}
	}
}

func TestTabletAudioKeepsThePCMFormatAndRejectsUnsupportedChannels(t *testing.T) {
	var output bytes.Buffer
	relay, err := newTabletRelay(&output)
	if err != nil {
		t.Fatal(err)
	}
	defer relay.close()
	frame := &tuyalan.AudioFrame{SampleRate: 16000, Channels: 1, Samples: []byte{0x34, 0x12}}
	relay.audio(frame)
	packet := output.Bytes()
	if len(packet) != 13 || packet[0] != 2 || binary.BigEndian.Uint32(packet[1:]) != 8 || binary.BigEndian.Uint32(packet[5:]) != 16000 || !bytes.Equal(packet[11:], frame.Samples) {
		t.Fatal("incorrect PCM framing")
	}
	output.Reset()
	frame.Channels = 2
	relay.audio(frame)
	if output.Len() != 0 {
		t.Fatal("unsupported audio accepted")
	}
}

func TestTabletWaitsForFirstVideoOnEveryConnection(t *testing.T) {
	now := time.Now()
	old := now.Add(-time.Minute)
	for _, test := range []struct {
		name        string
		lastVideo   time.Time
		connectedAt time.Time
		stale       bool
	}{
		{"first connection", time.Time{}, now, false},
		{"reconnection", old, now, false},
		{"receiving video", now, old, false},
		{"never received video", time.Time{}, old, true},
		{"video stopped", old, old, true},
	} {
		t.Run(test.name, func(t *testing.T) {
			relay := &tabletRelay{lastVideo: test.lastVideo}
			if relay.videoStale(test.connectedAt) != test.stale {
				t.Fatal("incorrect video startup or stall deadline")
			}
		})
	}
}
