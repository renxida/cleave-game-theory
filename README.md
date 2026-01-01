# 00 - Abstract Game Theory Validation

**Status**: Complete
**Goal**: Validate that the core game design creates interesting prisoner's dilemma dynamics before investing in physics/graphics.

## Summary

Built a minimal abstract simulation to test whether linking/betrayal mechanics produce rock-paper-scissors dynamics between cooperation, defection, and loner strategies.

**Result**: Yes. The architecture has game-theoretic potential.

## What We Built

### Core Simulation (`core/`)
- Agents with segment counts (health/size/score unified)
- Linking mechanic (agents can attach to form chains)
- Combat (front of chain takes damage, back is protected)
- Prey hunting (requires cooperation - solos do 1 damage)
- Predators (hunt solo agents, forcing cooperation)
- Kill loot transfer (betrayal is rewarding)
- Minimal spatial model (2D positions, vision/attack range)

### Strategy Tournament (`training/`)
11 hard-coded strategies tested:
- **Loner** - Never links, eats food, flees threats
- **AlwaysCooperate** - Links with anyone, never betrays
- **AlwaysDefect** - Links then betrays when partner weakens
- **TitForTat** - Cooperates unless betrayed before
- **Opportunist** - Betrays only when partner is very weak
- **Hunter** - Aggressive solo when strong, links when weak
- **Adaptive** - Switches between loner/coop based on context
- **Bully** - Exploits weak, leeches off strong
- **GenerousTFT** - Like TFT but forgives when strong
- **SuspiciousTFT** - Defects first to test partners
- **Scavenger** - Avoids fights, finishes off wounded

## Key Findings

### RPS Triangle Achieved
```
Cooperators > Loners    (can hunt prey together)
Defectors > Cooperators (betray after prey fights)
Loners > Defectors      (nothing to exploit)
```

### No Dominant Strategy
All new strategies (Adaptive, Bully, GenerousTFT, etc.) failed to beat all three base strategies. GenerousTFT came closest (2/3) but loses to pure Cooperators, creating an extended cycle.

### Critical Mechanics

| Mechanic | Why It Matters |
|----------|----------------|
| Solo prey damage = 1 | Forces cooperation for big rewards |
| Prey fights back (damages front) | Creates differential commitment |
| Predators hunt solos | Punishes isolation |
| Kill loot (80%) | Makes betrayal rewarding |
| Fast unlink (delay=2, cost=0) | Enables betrayal |
| Link attack bonus (1.8x) | Rewards cooperation |

### Config That Works
```rust
Config {
    food_spawn_rate: 1,
    max_food: 20,
    prey_spawn_interval: 40,
    prey_value: 20,
    prey_segments: 25,
    predator_damage: 6,
    predator_spawn_interval: 60,
    max_predators: 2,
    link_attack_bonus: 1.8,
    kill_loot_fraction: 0.8,
    unlink_delay: 2,
    unlink_cost: 0,
    combat_damage: 3,
    // ... defaults for rest
}
```

## What's NOT Here

- Real physics (just point masses)
- Segment chains (just counts)
- Collision
- Terrain/obstacles
- Graphics
- Networking
- RL training

## Running It

```bash
cd explorations/00_abstract_game_theory
cargo run --release
```

## Next Steps (for future explorations)

1. **01_physics** - Add Rain World-style body chunk physics
2. **02_client** - WebSocket server + Canvas renderer
3. **03_rl_env** - Gym-like environment wrapper for training
4. **04_full_game** - Integrate everything

## Lessons Learned

1. **Game theory first, physics later** - Validated core loop without 3 weeks of physics work
2. **Prey must fight back** - Without differential damage, defection doesn't beat cooperation
3. **Solos must struggle with prey** - Key to making cooperation valuable
4. **Predators create pressure** - Without them, loners dominate
5. **Parameter sensitivity is high** - Small config changes swing balance dramatically
