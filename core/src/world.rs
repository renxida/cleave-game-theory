use crate::config::Config;
use rand::{Rng, SeedableRng};
use rand::rngs::StdRng;
use std::collections::{BTreeMap, HashSet};

pub type AgentId = u32;

#[derive(Clone, Debug)]
pub struct Agent {
    pub id: AgentId,
    pub segments: u32,
    pub x: f32,
    pub y: f32,
    pub alive: bool,
    pub respawn_timer: u32,
    pub unlink_cooldown: u32,
    pub betrayers: HashSet<AgentId>,
    pub strategy_idx: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LinkState {
    Solo,
    LinkedTo(AgentId),
}

#[derive(Clone, Debug)]
pub struct Food { pub x: f32, pub y: f32 }

#[derive(Clone, Debug)]
pub struct Prey { pub id: u32, pub x: f32, pub y: f32, pub segments: u32 }

#[derive(Clone, Debug)]
pub struct Predator { pub id: u32, pub x: f32, pub y: f32, pub target: Option<AgentId> }

#[derive(Clone, Debug)]
pub enum Action {
    MoveTo(f32, f32),
    LinkWith(AgentId),
    Unlink,
    Attack(AgentId),
    AttackPrey(u32),
    Idle,
}

#[derive(Clone, Debug)]
pub struct Perception {
    pub self_id: AgentId,
    pub self_segments: u32,
    pub self_pos: (f32, f32),
    pub link_state: LinkState,
    pub unlink_cooldown: u32,
    pub visible_agents: Vec<VisibleAgent>,
    pub visible_food: Vec<(f32, f32)>,
    pub visible_prey: Vec<VisiblePrey>,
    pub visible_predators: Vec<VisiblePredator>,
    pub chain_members: Vec<AgentId>,
}

#[derive(Clone, Debug)]
pub struct VisiblePrey { pub id: u32, pub pos: (f32, f32), pub segments: u32, pub distance: f32 }

#[derive(Clone, Debug)]
pub struct VisiblePredator { pub id: u32, pub pos: (f32, f32), pub distance: f32 }

#[derive(Clone, Debug)]
pub struct VisibleAgent {
    pub id: AgentId,
    pub segments: u32,
    pub pos: (f32, f32),
    pub distance: f32,
    pub is_linked: bool,
    pub was_betrayer: bool,
}

pub struct World {
    pub config: Config,
    pub agents: BTreeMap<AgentId, Agent>,
    pub links: BTreeMap<AgentId, LinkState>,
    pub food: Vec<Food>,
    pub prey: Vec<Prey>,
    pub predators: Vec<Predator>,
    pub tick: u32,
    next_agent_id: AgentId,
    next_prey_id: u32,
    next_predator_id: u32,
    rng: StdRng,
}

impl World {
    pub fn new(config: Config) -> Self {
        Self::with_seed(config, 42)
    }

    pub fn with_seed(config: Config, seed: u64) -> Self {
        Self {
            config,
            agents: BTreeMap::new(),
            links: BTreeMap::new(),
            food: Vec::new(),
            prey: Vec::new(),
            predators: Vec::new(),
            tick: 0,
            next_agent_id: 0,
            next_prey_id: 0,
            next_predator_id: 0,
            rng: StdRng::seed_from_u64(seed),
        }
    }

    pub fn spawn_agent(&mut self, strategy_idx: usize) -> AgentId {
        let id = self.next_agent_id;
        self.next_agent_id += 1;

        self.agents.insert(id, Agent {
            id,
            segments: self.config.initial_segments,
            x: self.rng.gen::<f32>() * self.config.world_size,
            y: self.rng.gen::<f32>() * self.config.world_size,
            alive: true,
            respawn_timer: 0,
            unlink_cooldown: 0,
            betrayers: HashSet::new(),
            strategy_idx,
        });
        self.links.insert(id, LinkState::Solo);
        id
    }

    pub fn spawn_food(&mut self) {
        for _ in 0..self.config.food_spawn_rate {
            if self.food.len() >= self.config.max_food { break; }
            self.food.push(Food {
                x: self.rng.gen::<f32>() * self.config.world_size,
                y: self.rng.gen::<f32>() * self.config.world_size,
            });
        }
    }

    fn spawn_prey(&mut self) {
        if self.tick % self.config.prey_spawn_interval == 0 && self.prey.len() < self.config.max_prey {
            let id = self.next_prey_id;
            self.next_prey_id += 1;
            self.prey.push(Prey {
                id,
                x: self.rng.gen::<f32>() * self.config.world_size,
                y: self.rng.gen::<f32>() * self.config.world_size,
                segments: self.config.prey_segments,
            });
        }
    }

    fn spawn_predator(&mut self) {
        if self.tick % self.config.predator_spawn_interval == 0 && self.predators.len() < self.config.max_predators {
            let id = self.next_predator_id;
            self.next_predator_id += 1;
            self.predators.push(Predator {
                id,
                x: self.rng.gen::<f32>() * self.config.world_size,
                y: self.rng.gen::<f32>() * self.config.world_size,
                target: None,
            });
        }
    }

    fn distance(&self, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
        let dx = (x2 - x1).abs().min(self.config.world_size - (x2 - x1).abs());
        let dy = (y2 - y1).abs().min(self.config.world_size - (y2 - y1).abs());
        (dx * dx + dy * dy).sqrt()
    }

    pub fn get_perception(&self, agent_id: AgentId) -> Option<Perception> {
        let agent = self.agents.get(&agent_id)?;
        if !agent.alive { return None; }

        let mut visible_agents = Vec::new();
        let mut visible_food = Vec::new();
        let mut visible_prey = Vec::new();
        let mut visible_predators = Vec::new();

        for (other_id, other) in &self.agents {
            if *other_id == agent_id || !other.alive { continue; }
            let dist = self.distance(agent.x, agent.y, other.x, other.y);
            if dist <= self.config.vision_range {
                visible_agents.push(VisibleAgent {
                    id: *other_id,
                    segments: other.segments,
                    pos: (other.x, other.y),
                    distance: dist,
                    is_linked: self.links.get(other_id) != Some(&LinkState::Solo),
                    was_betrayer: agent.betrayers.contains(other_id),
                });
            }
        }

        for food in &self.food {
            let dist = self.distance(agent.x, agent.y, food.x, food.y);
            if dist <= self.config.vision_range {
                visible_food.push((food.x, food.y));
            }
        }

        for prey in &self.prey {
            let dist = self.distance(agent.x, agent.y, prey.x, prey.y);
            if dist <= self.config.vision_range {
                visible_prey.push(VisiblePrey {
                    id: prey.id, pos: (prey.x, prey.y), segments: prey.segments, distance: dist,
                });
            }
        }

        for predator in &self.predators {
            let dist = self.distance(agent.x, agent.y, predator.x, predator.y);
            if dist <= self.config.vision_range {
                visible_predators.push(VisiblePredator {
                    id: predator.id, pos: (predator.x, predator.y), distance: dist,
                });
            }
        }

        Some(Perception {
            self_id: agent_id,
            self_segments: agent.segments,
            self_pos: (agent.x, agent.y),
            link_state: self.links.get(&agent_id).cloned().unwrap_or(LinkState::Solo),
            unlink_cooldown: agent.unlink_cooldown,
            visible_agents,
            visible_food,
            visible_prey,
            visible_predators,
            chain_members: self.get_chain(agent_id),
        })
    }

    fn get_chain(&self, agent_id: AgentId) -> Vec<AgentId> {
        let mut chain = vec![agent_id];
        let mut visited = HashSet::new();
        visited.insert(agent_id);

        let mut current = agent_id;
        while let Some(LinkState::LinkedTo(next)) = self.links.get(&current) {
            if visited.contains(next) { break; }
            visited.insert(*next);
            chain.push(*next);
            current = *next;
        }

        for (id, state) in &self.links {
            if let LinkState::LinkedTo(target) = state {
                if *target == agent_id && !visited.contains(id) {
                    chain.insert(0, *id);
                }
            }
        }
        chain
    }

    fn get_full_chain(&self, any_member: AgentId) -> Vec<AgentId> {
        let mut head = any_member;
        let mut visited = HashSet::new();

        loop {
            visited.insert(head);
            let mut found = false;
            for (id, state) in &self.links {
                if let LinkState::LinkedTo(target) = state {
                    if *target == head && !visited.contains(id) {
                        head = *id;
                        found = true;
                        break;
                    }
                }
            }
            if !found { break; }
        }

        let mut chain = vec![head];
        let mut current = head;
        visited.clear();
        visited.insert(head);

        while let Some(LinkState::LinkedTo(next)) = self.links.get(&current) {
            if visited.contains(next) { break; }
            if !self.agents.get(next).map(|a| a.alive).unwrap_or(false) { break; }
            visited.insert(*next);
            chain.push(*next);
            current = *next;
        }
        chain
    }

    pub fn step(&mut self, actions: &BTreeMap<AgentId, Action>) {
        self.tick += 1;
        self.spawn_food();
        self.spawn_prey();
        self.spawn_predator();

        // Cooldowns and respawns
        for agent in self.agents.values_mut() {
            if agent.unlink_cooldown > 0 { agent.unlink_cooldown -= 1; }
            if !agent.alive && agent.respawn_timer > 0 {
                agent.respawn_timer -= 1;
                if agent.respawn_timer == 0 {
                    agent.alive = true;
                    agent.segments = self.config.initial_segments;
                    agent.x = self.rng.gen::<f32>() * self.config.world_size;
                    agent.y = self.rng.gen::<f32>() * self.config.world_size;
                }
            }
        }

        // Unlinks
        let unlinkers: Vec<_> = actions.iter()
            .filter(|(id, a)| matches!(a, Action::Unlink) && matches!(self.links.get(id), Some(LinkState::LinkedTo(_))))
            .map(|(id, _)| *id)
            .collect();

        for agent_id in unlinkers {
            self.links.insert(agent_id, LinkState::Solo);
            if let Some(agent) = self.agents.get_mut(&agent_id) {
                agent.unlink_cooldown = self.config.unlink_delay;
                agent.segments = agent.segments.saturating_sub(self.config.unlink_cost);
            }
        }

        // Links
        for (agent_id, action) in actions {
            if let Action::LinkWith(target_id) = action {
                let (agent_pos, agent_ok) = self.agents.get(agent_id)
                    .map(|a| ((a.x, a.y), a.alive && a.unlink_cooldown == 0))
                    .unwrap_or(((0.0, 0.0), false));
                let target_pos = self.agents.get(target_id).filter(|t| t.alive).map(|t| (t.x, t.y));

                if agent_ok && target_pos.is_some() {
                    let (tx, ty) = target_pos.unwrap();
                    if self.distance(agent_pos.0, agent_pos.1, tx, ty) <= self.config.attack_range {
                        if self.links.get(agent_id) == Some(&LinkState::Solo) {
                            self.links.insert(*agent_id, LinkState::LinkedTo(*target_id));
                        }
                    }
                }
            }
        }

        // Attacks on agents
        let mut damage_queue: Vec<(AgentId, u32, Option<AgentId>)> = Vec::new();

        for (agent_id, action) in actions {
            if let Action::Attack(target_id) = action {
                let agent = match self.agents.get(agent_id) {
                    Some(a) if a.alive && a.unlink_cooldown == 0 => a,
                    _ => continue,
                };
                let target = match self.agents.get(target_id) {
                    Some(t) if t.alive => t,
                    _ => continue,
                };

                let my_chain = self.get_full_chain(*agent_id);
                if my_chain.contains(target_id) { continue; }

                if self.distance(agent.x, agent.y, target.x, target.y) <= self.config.attack_range {
                    let damage = if my_chain.len() > 1 {
                        (self.config.combat_damage as f32 * self.config.link_attack_bonus) as u32
                    } else {
                        self.config.combat_damage
                    };
                    let target_chain = self.get_full_chain(*target_id);
                    damage_queue.push((target_chain[0], damage, Some(*agent_id)));
                }
            }
        }

        // Apply agent damage
        let mut deaths: Vec<(AgentId, Option<AgentId>, u32)> = Vec::new();
        for (target_id, damage, attacker) in damage_queue {
            if let Some(agent) = self.agents.get_mut(&target_id) {
                if agent.segments > damage {
                    agent.segments -= damage;
                } else {
                    let lost = agent.segments;
                    agent.segments = 0;
                    agent.alive = false;
                    agent.respawn_timer = self.config.respawn_delay;
                    deaths.push((target_id, attacker, lost));
                }
            }
        }

        // Handle deaths: unlink, loot transfer, record betrayal
        for (dead_id, killer, segments_lost) in &deaths {
            for (_id, state) in self.links.iter_mut() {
                if let LinkState::LinkedTo(target) = state {
                    if target == dead_id { *state = LinkState::Solo; }
                }
            }
            self.links.insert(*dead_id, LinkState::Solo);

            if let Some(killer_id) = killer {
                let loot = (*segments_lost as f32 * self.config.kill_loot_fraction) as u32;
                if let Some(k) = self.agents.get_mut(killer_id) { k.segments += loot; }
                if let Some(d) = self.agents.get_mut(dead_id) { d.betrayers.insert(*killer_id); }
            }
        }

        // Attacks on prey
        let mut prey_damage: BTreeMap<u32, (u32, Vec<AgentId>)> = BTreeMap::new();
        for (agent_id, action) in actions {
            if let Action::AttackPrey(prey_id) = action {
                let agent = match self.agents.get(agent_id) {
                    Some(a) if a.alive && a.unlink_cooldown == 0 => a,
                    _ => continue,
                };
                if let Some(prey) = self.prey.iter().find(|p| p.id == *prey_id) {
                    if self.distance(agent.x, agent.y, prey.x, prey.y) <= self.config.attack_range {
                        let chain = self.get_full_chain(*agent_id);
                        let damage = if chain.len() > 1 {
                            (self.config.combat_damage as f32 * self.config.link_attack_bonus * chain.len() as f32) as u32
                        } else {
                            1 // Solos barely scratch prey
                        };
                        let entry = prey_damage.entry(*prey_id).or_insert((0, Vec::new()));
                        entry.0 += damage;
                        if !entry.1.contains(agent_id) { entry.1.push(*agent_id); }
                    }
                }
            }
        }

        // Prey counterattacks: front of chain takes damage
        for (_prey_id, (_damage, attackers)) in &prey_damage {
            for &attacker_id in attackers {
                let front = self.get_full_chain(attacker_id)[0];
                if let Some(agent) = self.agents.get_mut(&front) {
                    agent.segments = agent.segments.saturating_sub(1);
                }
            }
        }

        // Kill prey, reward attackers
        let mut dead_prey = Vec::new();
        for (prey_id, (damage, attackers)) in prey_damage {
            if let Some(prey) = self.prey.iter_mut().find(|p| p.id == prey_id) {
                if prey.segments > damage {
                    prey.segments -= damage;
                } else {
                    dead_prey.push(prey_id);
                    let reward = self.config.prey_value / attackers.len().max(1) as u32;
                    for id in attackers {
                        if let Some(a) = self.agents.get_mut(&id) { a.segments += reward; }
                    }
                }
            }
        }
        self.prey.retain(|p| !dead_prey.contains(&p.id));

        // Predators hunt solo agents
        let solo_agents: Vec<_> = self.agents.iter()
            .filter(|(id, a)| a.alive && self.links.get(id) == Some(&LinkState::Solo))
            .map(|(id, a)| (*id, a.x, a.y))
            .collect();

        let mut predator_attacks: Vec<(AgentId, u32)> = Vec::new();
        for predator in &mut self.predators {
            let nearest = solo_agents.iter()
                .map(|(id, x, y)| (*id, ((predator.x - x).powi(2) + (predator.y - y).powi(2)).sqrt()))
                .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap());

            if let Some((target_id, dist)) = nearest {
                predator.target = Some(target_id);
                if dist <= 3.0 {
                    predator_attacks.push((target_id, self.config.predator_damage));
                } else if let Some((_, tx, ty)) = solo_agents.iter().find(|(id, _, _)| *id == target_id) {
                    let d = dist.max(0.1);
                    predator.x += (tx - predator.x) / d * self.config.predator_speed;
                    predator.y += (ty - predator.y) / d * self.config.predator_speed;
                    predator.x = predator.x.rem_euclid(self.config.world_size);
                    predator.y = predator.y.rem_euclid(self.config.world_size);
                }
            } else {
                predator.target = None;
                predator.x = (predator.x + self.rng.gen::<f32>() * 2.0 - 1.0).rem_euclid(self.config.world_size);
                predator.y = (predator.y + self.rng.gen::<f32>() * 2.0 - 1.0).rem_euclid(self.config.world_size);
            }
        }

        for (target_id, damage) in predator_attacks {
            if let Some(agent) = self.agents.get_mut(&target_id) {
                if agent.segments > damage {
                    agent.segments -= damage;
                } else {
                    agent.segments = 0;
                    agent.alive = false;
                    agent.respawn_timer = self.config.respawn_delay;
                    self.links.insert(target_id, LinkState::Solo);
                }
            }
        }

        // Movement
        for (agent_id, action) in actions {
            if let Action::MoveTo(tx, ty) = action {
                if let Some(agent) = self.agents.get_mut(agent_id) {
                    if !agent.alive { continue; }
                    let dx = tx - agent.x;
                    let dy = ty - agent.y;
                    let dist = (dx * dx + dy * dy).sqrt();
                    if dist > 0.0 {
                        let move_dist = dist.min(self.config.move_speed);
                        agent.x = (agent.x + dx / dist * move_dist).rem_euclid(self.config.world_size);
                        agent.y = (agent.y + dy / dist * move_dist).rem_euclid(self.config.world_size);
                    }
                }
            }
        }

        // Linked agents follow
        let links: Vec<_> = self.links.iter()
            .filter_map(|(id, s)| if let LinkState::LinkedTo(t) = s { Some((*id, *t)) } else { None })
            .collect();

        for (follower_id, target_id) in links {
            let target_pos = self.agents.get(&target_id).map(|a| (a.x, a.y));
            if let (Some((tx, ty)), Some(follower)) = (target_pos, self.agents.get_mut(&follower_id)) {
                let dx = tx - follower.x;
                let dy = ty - follower.y;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist > self.config.attack_range * 0.5 {
                    let move_dist = (dist - self.config.attack_range * 0.5).min(self.config.move_speed);
                    follower.x = (follower.x + dx / dist * move_dist).rem_euclid(self.config.world_size);
                    follower.y = (follower.y + dy / dist * move_dist).rem_euclid(self.config.world_size);
                }
            }
        }

        // Eat food
        let mut eaten = Vec::new();
        for (i, food) in self.food.iter().enumerate() {
            for agent in self.agents.values_mut() {
                if !agent.alive { continue; }
                if ((food.x - agent.x).powi(2) + (food.y - agent.y).powi(2)).sqrt() <= self.config.attack_range {
                    agent.segments += self.config.food_value;
                    eaten.push(i);
                    break;
                }
            }
        }
        for i in eaten.into_iter().rev() { self.food.swap_remove(i); }
    }
}
