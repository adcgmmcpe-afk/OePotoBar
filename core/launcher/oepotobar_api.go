package launcher

import (
	"context"
	"crypto/ecdsa"
	"os"

	"github.com/hashimthearab/rust-mcbe/core/oepotobarapi"
)

// StartOePotoBarAPI owns the account's OePotoBar API connection until shutdown or sign-out.
func (s *Service) StartOePotoBarAPI(ctx context.Context, onRelease func(oepotobarapi.Release), onServersChanged func(revision uint64)) *oepotobarapi.Shared {
	var token oepotobarapi.TokenSource
	if s.cfg.Account != nil {
		token = func(ctx context.Context, key *ecdsa.PublicKey) (string, error) {
			account, err := s.source()
			if err != nil {
				return "", err
			}
			return account.MultiplayerToken(ctx, key)
		}
	}
	account := oepotobarapi.New(ctx, oepotobarapi.Options{Token: token, OnRelease: onRelease, OnServersChanged: onServersChanged, Logger: s.logger})
	var share *oepotobarapi.Client
	if base := shareBase(); base != "" {
		share = oepotobarapi.New(ctx, oepotobarapi.Options{Base: base, ProofPrefix: oepotobarapi.ShareProofPrefix,
			Token: token, Logger: s.logger.With("service", "share")})
	}
	client := oepotobarapi.NewShared(account, share)
	s.oepotobar = client
	return client
}

// shareBase is the shipped share service, or the one a developer runs locally.
func shareBase() string {
	if base := os.Getenv("OEPOTOBAR_SHARE_URL"); base != "" {
		return base
	}
	return oepotobarapi.ShareBaseURL
}
