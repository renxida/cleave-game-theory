use crate::world::{Action, LinkState, Perception, VisibleAgent};

pub trait Strategy: Send + Sync {
    fn name(&self) -> &'static str;
    fn decide(&self, perception: &Perception) -> Action;
}

fn flee_predator(p: &Perception) -> Option<Action> {
    let pred = p.visible_predators.iter().min_by(|a, b| a.distance.partial_cmp(&b.distance).unwrap())?;
    if pred.distance < 10.0 {
        let (dx, dy) = (p.self_pos.0 - pred.pos.0, p.self_pos.1 - pred.pos.1);
        let dist = (dx * dx + dy * dy).sqrt().max(0.1);
        Some(Action::MoveTo(p.self_pos.0 + dx / dist * 10.0, p.self_pos.1 + dy / dist * 10.0))
    } else { None }
}

fn flee_from(p: &Perception, pos: (f32, f32)) -> Action {
    let (dx, dy) = (p.self_pos.0 - pos.0, p.self_pos.1 - pos.1);
    let dist = (dx * dx + dy * dy).sqrt().max(0.1);
    Action::MoveTo(p.self_pos.0 + dx / dist * 10.0, p.self_pos.1 + dy / dist * 10.0)
}

fn find_link_partner<'a>(p: &'a Perception, filter: impl Fn(&VisibleAgent) -> bool) -> Option<&'a VisibleAgent> {
    p.visible_agents.iter()
        .filter(|a| !a.is_linked && filter(a))
        .min_by_key(|a| (a.segments as i32 - p.self_segments as i32).abs())
}

fn find_enemy(p: &Perception) -> Option<&VisibleAgent> {
    p.visible_agents.iter()
        .filter(|a| !p.chain_members.contains(&a.id))
        .filter(|a| a.was_betrayer || !a.is_linked)
        .min_by(|a, b| a.distance.partial_cmp(&b.distance).unwrap())
}

fn nearest_prey(p: &Perception) -> Option<&crate::world::VisiblePrey> {
    p.visible_prey.iter().min_by(|a, b| a.distance.partial_cmp(&b.distance).unwrap())
}

fn hunt_prey(p: &Perception) -> Option<Action> {
    if p.chain_members.len() <= 1 { return None; }
    let prey = nearest_prey(p)?;
    Some(if prey.distance <= 3.0 { Action::AttackPrey(prey.id) } else { Action::MoveTo(prey.pos.0, prey.pos.1) })
}

fn move_or_link(partner: &VisibleAgent) -> Action {
    if partner.distance <= 3.0 { Action::LinkWith(partner.id) } else { Action::MoveTo(partner.pos.0, partner.pos.1) }
}

fn move_or_attack(target: &VisibleAgent) -> Action {
    if target.distance <= 3.0 { Action::Attack(target.id) } else { Action::MoveTo(target.pos.0, target.pos.1) }
}

fn seek_food(p: &Perception) -> Action {
    p.visible_food.first().map(|(x, y)| Action::MoveTo(*x, *y)).unwrap_or(Action::Idle)
}

// === STRATEGIES ===

/// Never links. Eats food, flees threats.
pub struct Loner;
impl Strategy for Loner {
    fn name(&self) -> &'static str { "Loner" }
    fn decide(&self, p: &Perception) -> Action {
        if matches!(p.link_state, LinkState::LinkedTo(_)) { return Action::Unlink; }
        if let Some(a) = flee_predator(p) { return a; }
        if let Some(t) = p.visible_agents.iter().filter(|a| a.segments > p.self_segments || a.distance < 5.0)
            .min_by(|a, b| a.distance.partial_cmp(&b.distance).unwrap()) {
            if t.distance < 8.0 { return flee_from(p, t.pos); }
        }
        seek_food(p)
    }
}

/// Always links, never betrays. Hunts prey cooperatively.
pub struct AlwaysCooperate;
impl Strategy for AlwaysCooperate {
    fn name(&self) -> &'static str { "AlwaysCooperate" }
    fn decide(&self, p: &Perception) -> Action {
        if matches!(p.link_state, LinkState::Solo) {
            if let Some(a) = flee_predator(p) { return a; }
            if p.unlink_cooldown == 0 {
                if let Some(partner) = find_link_partner(p, |_| true) { return move_or_link(partner); }
            }
        }
        if let Some(a) = hunt_prey(p) { return a; }
        if let Some(enemy) = find_enemy(p) { return move_or_attack(enemy); }
        seek_food(p)
    }
}

/// Links then betrays when partner weakens. Needs cooperators to exploit.
pub struct AlwaysDefect;
impl Strategy for AlwaysDefect {
    fn name(&self) -> &'static str { "AlwaysDefect" }
    fn decide(&self, p: &Perception) -> Action {
        if matches!(p.link_state, LinkState::Solo) {
            if let Some(a) = flee_predator(p) { return a; }
        }
        if let LinkState::LinkedTo(partner_id) = p.link_state {
            if let Some(partner) = p.visible_agents.iter().find(|a| a.id == partner_id) {
                if partner.segments < p.self_segments * 2 / 3 { return Action::Unlink; }
            }
        }
        if matches!(p.link_state, LinkState::Solo) {
            if p.unlink_cooldown > 0 {
                if let Some(t) = p.visible_agents.iter().filter(|a| a.segments < p.self_segments && a.distance <= 3.0).min_by_key(|a| a.segments) {
                    return Action::Attack(t.id);
                }
            }
            if p.unlink_cooldown == 0 {
                if let Some(partner) = find_link_partner(p, |a| a.is_linked || a.segments > 5) { return move_or_link(partner); }
            }
        }
        if let Some(a) = hunt_prey(p) { return a; }
        if p.chain_members.len() > 1 { if let Some(e) = find_enemy(p) { return move_or_attack(e); } }
        seek_food(p)
    }
}

/// Cooperates unless betrayed before.
pub struct TitForTat;
impl Strategy for TitForTat {
    fn name(&self) -> &'static str { "TitForTat" }
    fn decide(&self, p: &Perception) -> Action {
        if matches!(p.link_state, LinkState::Solo) {
            if let Some(a) = flee_predator(p) { return a; }
            if p.unlink_cooldown == 0 {
                if let Some(partner) = find_link_partner(p, |a| !a.was_betrayer) { return move_or_link(partner); }
            }
        }
        if let LinkState::LinkedTo(id) = p.link_state {
            if p.visible_agents.iter().any(|a| a.id == id && a.was_betrayer) { return Action::Unlink; }
        }
        if let Some(a) = hunt_prey(p) { return a; }
        if let Some(e) = find_enemy(p) { return move_or_attack(e); }
        seek_food(p)
    }
}

/// Links, betrays only when partner is severely weakened.
pub struct Opportunist;
impl Strategy for Opportunist {
    fn name(&self) -> &'static str { "Opportunist" }
    fn decide(&self, p: &Perception) -> Action {
        if matches!(p.link_state, LinkState::Solo) {
            if let Some(a) = flee_predator(p) { return a; }
        }
        if let LinkState::LinkedTo(id) = p.link_state {
            if let Some(partner) = p.visible_agents.iter().find(|a| a.id == id) {
                if partner.segments < p.self_segments / 2 { return Action::Unlink; }
            }
        }
        if matches!(p.link_state, LinkState::Solo) && p.unlink_cooldown == 0 {
            if let Some(t) = p.visible_agents.iter().filter(|a| !a.is_linked && a.segments < p.self_segments / 2 && a.distance <= 5.0).min_by_key(|a| a.segments) {
                return move_or_attack(t);
            }
            if let Some(partner) = find_link_partner(p, |_| true) { return move_or_link(partner); }
        }
        if let Some(a) = hunt_prey(p) { return a; }
        if let Some(e) = find_enemy(p) { return move_or_attack(e); }
        seek_food(p)
    }
}

/// Aggressive when strong, links when weak.
pub struct Hunter;
impl Strategy for Hunter {
    fn name(&self) -> &'static str { "Hunter" }
    fn decide(&self, p: &Perception) -> Action {
        if matches!(p.link_state, LinkState::Solo) && p.self_segments < 15 {
            if let Some(a) = flee_predator(p) { return a; }
        }
        if p.self_segments > 15 {
            if matches!(p.link_state, LinkState::LinkedTo(_)) { return Action::Unlink; }
            if let Some(t) = p.visible_agents.iter().filter(|a| a.segments < p.self_segments && !a.is_linked).min_by(|a, b| a.distance.partial_cmp(&b.distance).unwrap()) {
                return move_or_attack(t);
            }
        }
        if p.self_segments < 8 && matches!(p.link_state, LinkState::Solo) && p.unlink_cooldown == 0 {
            if let Some(partner) = find_link_partner(p, |a| a.segments > 10) { return move_or_link(partner); }
        }
        if let Some(a) = hunt_prey(p) { return a; }
        if let Some(e) = find_enemy(p) { if e.distance <= 3.0 { return Action::Attack(e.id); } }
        seek_food(p)
    }
}

/// Switches between loner/coop based on strength and threats.
pub struct Adaptive;
impl Strategy for Adaptive {
    fn name(&self) -> &'static str { "Adaptive" }
    fn decide(&self, p: &Perception) -> Action {
        if matches!(p.link_state, LinkState::Solo) {
            if let Some(a) = flee_predator(p) { return a; }
        }
        let dominated = p.visible_agents.iter().filter(|a| a.segments > p.self_segments * 3 / 2).count() >= 2;
        let can_hunt = p.visible_agents.iter().any(|a| a.segments < p.self_segments / 2);

        if (p.self_segments < 8 || dominated) && matches!(p.link_state, LinkState::Solo) && p.unlink_cooldown == 0 {
            if let Some(partner) = find_link_partner(p, |_| true) { return move_or_link(partner); }
        }
        if p.self_segments > 20 && can_hunt {
            if matches!(p.link_state, LinkState::LinkedTo(_)) { return Action::Unlink; }
            if let Some(t) = p.visible_agents.iter().filter(|a| a.segments < p.self_segments / 2 && !a.is_linked).min_by(|a, b| a.distance.partial_cmp(&b.distance).unwrap()) {
                return move_or_attack(t);
            }
        }
        if let Some(a) = hunt_prey(p) { return a; }
        seek_food(p)
    }
}

/// Exploits weak, leeches off strong.
pub struct Bully;
impl Strategy for Bully {
    fn name(&self) -> &'static str { "Bully" }
    fn decide(&self, p: &Perception) -> Action {
        if matches!(p.link_state, LinkState::Solo) {
            if let Some(a) = flee_predator(p) { return a; }
        }
        if let LinkState::LinkedTo(id) = p.link_state {
            if let Some(partner) = p.visible_agents.iter().find(|a| a.id == id) {
                if partner.segments < p.self_segments { return Action::Unlink; }
            }
        }
        if matches!(p.link_state, LinkState::Solo) && p.unlink_cooldown == 0 {
            if let Some(t) = p.visible_agents.iter().filter(|a| a.segments < p.self_segments * 2 / 3 && a.distance <= 5.0).min_by_key(|a| a.segments) {
                return move_or_attack(t);
            }
            if let Some(partner) = p.visible_agents.iter().filter(|a| !a.is_linked && a.segments >= p.self_segments).min_by(|a, b| a.distance.partial_cmp(&b.distance).unwrap()) {
                return move_or_link(partner);
            }
        }
        if let Some(a) = hunt_prey(p) { return a; }
        seek_food(p)
    }
}

/// Like TitForTat but forgives betrayers when strong.
pub struct GenerousTFT;
impl Strategy for GenerousTFT {
    fn name(&self) -> &'static str { "GenerousTFT" }
    fn decide(&self, p: &Perception) -> Action {
        if matches!(p.link_state, LinkState::Solo) {
            if let Some(a) = flee_predator(p) { return a; }
            if p.unlink_cooldown == 0 {
                let forgive = p.self_segments > 15;
                if let Some(partner) = find_link_partner(p, |a| !a.was_betrayer || forgive) { return move_or_link(partner); }
            }
        }
        if let Some(a) = hunt_prey(p) { return a; }
        if let Some(e) = find_enemy(p) { if e.distance <= 3.0 { return Action::Attack(e.id); } }
        seek_food(p)
    }
}

/// Defects first to test partners, then cooperates.
pub struct SuspiciousTFT;
impl Strategy for SuspiciousTFT {
    fn name(&self) -> &'static str { "SuspiciousTFT" }
    fn decide(&self, p: &Perception) -> Action {
        if matches!(p.link_state, LinkState::Solo) {
            if let Some(a) = flee_predator(p) { return a; }
        }
        if let LinkState::LinkedTo(id) = p.link_state {
            if let Some(partner) = p.visible_agents.iter().find(|a| a.id == id) {
                if partner.segments >= p.self_segments && p.self_segments > 8 { return Action::Unlink; }
            }
        }
        if matches!(p.link_state, LinkState::Solo) && p.unlink_cooldown == 0 {
            if let Some(partner) = find_link_partner(p, |a| !a.was_betrayer) { return move_or_link(partner); }
        }
        if let Some(a) = hunt_prey(p) { return a; }
        seek_food(p)
    }
}

/// Avoids fights, finishes off the wounded.
pub struct Scavenger;
impl Strategy for Scavenger {
    fn name(&self) -> &'static str { "Scavenger" }
    fn decide(&self, p: &Perception) -> Action {
        if let Some(a) = flee_predator(p) { return a; }
        if matches!(p.link_state, LinkState::LinkedTo(_)) { return Action::Unlink; }
        if let Some(t) = p.visible_agents.iter().filter(|a| a.segments < 5 && a.segments < p.self_segments / 2).min_by_key(|a| a.segments) {
            if t.distance <= 3.0 { return Action::Attack(t.id); }
            if t.distance <= 8.0 { return Action::MoveTo(t.pos.0, t.pos.1); }
        }
        if let Some(agent) = p.visible_agents.iter().min_by(|a, b| a.distance.partial_cmp(&b.distance).unwrap()) {
            if agent.distance < 6.0 && agent.segments >= p.self_segments { return flee_from(p, agent.pos); }
        }
        seek_food(p)
    }
}

pub fn all_strategies() -> Vec<Box<dyn Strategy>> {
    vec![
        Box::new(Loner), Box::new(AlwaysCooperate), Box::new(AlwaysDefect),
        Box::new(TitForTat), Box::new(Opportunist), Box::new(Hunter),
        Box::new(Adaptive), Box::new(Bully), Box::new(GenerousTFT),
        Box::new(SuspiciousTFT), Box::new(Scavenger),
    ]
}
