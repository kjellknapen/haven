package main

import (
	"strings"
	"testing"
)

func TestConfigurationRejectsPublicTargetsAndIncompleteCredentials(t *testing.T) {
	valid := `{"device_id":"camera","address":"192.168.0.136","local_key":"0123456789abcdef","password":"device-password","uid":"account-user"}`
	if _, err := readConfig(strings.NewReader(valid)); err != nil {
		t.Fatal(err)
	}
	for _, value := range []string{
		strings.Replace(valid, "192.168.0.136", "8.8.8.8", 1),
		strings.Replace(valid, "192.168.0.136", "127.0.0.1", 1),
		strings.Replace(valid, "0123456789abcdef", "wrong", 1),
		strings.Replace(valid, "device-password", "", 1),
		strings.Replace(valid, "account-user", "", 1),
		`{"password":"` + strings.Repeat("x", 65536) + `"}`,
	} {
		if _, err := readConfig(strings.NewReader(value)); err == nil {
			t.Fatal("accepted invalid LAN audio configuration")
		}
	}
}
