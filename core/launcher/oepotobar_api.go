package launcher

import (
	"context"
	"crypto/ecdsa"

	"github.com/hashimthearab/rust-mcbe/core/oepotobarapi"
)

// StartOePotoBarAPI owns the account's OePotoBar API connection until shutdown or sign-out.
func (s *Service) StartOePotoBarAPI(ctx context.Context, onRelease func(oepotobarapi.Release)) *oepotobarapi.Client {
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
	client := oepotobarapi.New(ctx, oepotobarapi.Options{Token: token, OnRelease: onRelease, Logger: s.logger})
	s.oepotobar = client
	return client
}
