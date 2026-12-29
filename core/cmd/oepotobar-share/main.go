// Command oepotobar-share runs the cosmetics share service on $PORT (8080 by default).
package main

import (
	"context"
	"crypto/ecdsa"
	"errors"
	"fmt"
	"log/slog"
	"net/http"
	"os"
	"os/signal"
	"syscall"
	"time"

	"github.com/sandertv/gophertunnel/minecraft/protocol/login"
	"github.com/sandertv/gophertunnel/minecraft/service"

	"github.com/hashimthearab/rust-mcbe/core/oepotobarshare"
)

func main() {
	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer stop()
	if err := run(ctx); err != nil {
		slog.Error("share service stopped", "error", err)
		os.Exit(1)
	}
}

func run(ctx context.Context) error {
	verify, err := minecraftVerifier(ctx)
	if err != nil {
		return err
	}
	port := os.Getenv("PORT")
	if port == "" {
		port = "8080"
	}
	server := &http.Server{Addr: ":" + port, Handler: oepotobarshare.New(verify), ReadHeaderTimeout: 10 * time.Second}
	context.AfterFunc(ctx, func() { _ = server.Close() })
	slog.Info("share service ready", "port", port)
	if err := server.ListenAndServe(); !errors.Is(err, http.ErrServerClosed) {
		return err
	}
	return nil
}

// minecraftVerifier checks tokens against the keys Minecraft's authorization service publishes.
func minecraftVerifier(ctx context.Context) (oepotobarshare.Verifier, error) {
	discovery, err := service.Default(ctx)
	if err != nil {
		return nil, fmt.Errorf("discover minecraft services: %w", err)
	}
	environment := new(service.AuthorizationEnvironment)
	if err := discovery.Environment(environment); err != nil {
		return nil, fmt.Errorf("read authorization service: %w", err)
	}
	if err := environment.PreloadVerifier(ctx); err != nil {
		return nil, fmt.Errorf("load token keys: %w", err)
	}
	return func(ctx context.Context, token string) (oepotobarshare.Identity, error) {
		verifier, err := environment.VerifierContext(ctx)
		if err != nil {
			return oepotobarshare.Identity{}, err
		}
		verified, err := verifier.Verify(ctx, token)
		if err != nil {
			return oepotobarshare.Identity{}, err
		}
		var claims struct {
			XUID string `json:"xid"`
			Key  string `json:"cpk"`
		}
		if err := verified.Claims(&claims); err != nil {
			return oepotobarshare.Identity{}, err
		}
		key := new(ecdsa.PublicKey)
		if err := login.ParsePublicKey(claims.Key, key); err != nil {
			return oepotobarshare.Identity{}, err
		}
		return oepotobarshare.Identity{XUID: claims.XUID, Key: key}, nil
	}, nil
}
