package main

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/netip"
	"os"
	"os/signal"
	"sync/atomic"
	"syscall"
	"time"

	tuyalan "github.com/luukvisser/tuya-lan"
)

type config struct {
	DeviceID string `json:"device_id"`
	Address  string `json:"address"`
	LocalKey string `json:"local_key"`
	Password string `json:"password"`
	UID      string `json:"uid"`
}

func readConfig(input io.Reader) (config, error) {
	var c config
	decoder := json.NewDecoder(io.LimitReader(input, 65537))
	decoder.DisallowUnknownFields()
	if decoder.Decode(&c) != nil {
		return c, errors.New("invalid LAN audio configuration")
	}
	ip, err := netip.ParseAddr(c.Address)
	if err != nil || !ip.Is4() || !ip.IsPrivate() || len(c.LocalKey) != 16 ||
		len(c.DeviceID) == 0 || len(c.DeviceID) > 128 || len(c.UID) == 0 || len(c.UID) > 128 ||
		len(c.Password) == 0 || len(c.Password) > 128 {
		return c, errors.New("invalid LAN audio configuration")
	}
	return c, nil
}

func run() error {
	c, err := readConfig(os.Stdin)
	if err != nil {
		return err
	}
	ctx, cancel := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer cancel()
	go func() {
		_, _ = io.Copy(io.Discard, os.Stdin)
		cancel()
	}()
	var lastAudio atomic.Int64
	lastAudio.Store(time.Now().UnixNano())
	ended := make(chan error, 1)
	client := tuyalan.NewClient(c.DeviceID, c.LocalKey, c.Password, c.UID,
		[]string{c.Address}, []tuyalan.Version{tuyalan.V34}, nil,
		func(frame *tuyalan.AudioFrame) {
			if len(frame.Samples) > 0 {
				lastAudio.Store(time.Now().UnixNano())
			}
		})
	client.OnError = func(err error) {
		select {
		case ended <- err:
		default:
		}
	}
	start, stop := context.WithTimeout(ctx, 45*time.Second)
	err = client.Start(start)
	stop()
	if err != nil {
		if ctx.Err() != nil {
			return nil
		}
		return errors.New("LAN audio connection failed")
	}
	defer client.Close()
	tick := time.NewTicker(time.Second)
	defer tick.Stop()
	for {
		select {
		case <-ctx.Done():
			return nil
		case <-ended:
			return errors.New("LAN audio session ended")
		case <-tick.C:
			if time.Since(time.Unix(0, lastAudio.Load())) > 8*time.Second {
				return errors.New("LAN camera audio stopped")
			}
		}
	}
}

func main() {
	runner := run
	if len(os.Args) == 2 && os.Args[1] == "--tablet" {
		runner = runTablet
	} else if len(os.Args) != 1 {
		fmt.Fprintln(os.Stderr, "invalid camera helper arguments")
		os.Exit(1)
	}
	if err := runner(); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
