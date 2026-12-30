package main

import (
	"github.com/df-mc/dragonfly/server/block"
	"github.com/df-mc/dragonfly/server/block/cube"
	"github.com/df-mc/dragonfly/server/cmd"
	"github.com/df-mc/dragonfly/server/player"
	"github.com/df-mc/dragonfly/server/world"
)

const (
	trapdoorFloors      = 24
	trapdoorFloorHeight = 3
)

// trapdoorTower builds a shaft around the player with an open trapdoor in every floor above a
// closed one, for checks of climbing by jumping through and closing each behind you.
type trapdoorTower struct{}

func (trapdoorTower) Run(src cmd.Source, o *cmd.Output, tx *world.Tx) {
	p, ok := src.(*player.Player)
	if !ok {
		o.Error("Only players can use this fixture")
		return
	}
	base := cube.PosFromVec3(p.Position()).Side(cube.FaceUp)
	facing := p.Rotation().Direction().Opposite()
	for y := range trapdoorFloors * trapdoorFloorHeight {
		for x := -1; x <= 1; x++ {
			for z := -1; z <= 1; z++ {
				pos := base.Add(cube.Pos{x, y, z})
				switch {
				case x != 0 || z != 0:
					tx.SetBlock(pos, block.Wood{Wood: block.JungleWood()}, nil)
				case y%trapdoorFloorHeight == 0:
					tx.SetBlock(pos, block.WoodTrapdoor{Wood: block.OakWood(), Facing: facing, Open: y != 0}, nil)
				default:
					tx.SetBlock(pos, block.Air{}, nil)
				}
			}
		}
	}
	p.Teleport(base.Vec3Middle().Add(cube.Pos{0, 1}.Vec3()))
	o.Printf("Built %d floors", trapdoorFloors)
}
