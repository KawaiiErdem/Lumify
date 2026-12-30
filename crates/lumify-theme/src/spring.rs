/// Damped harmonic spring physics for tactile UI motion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringConfig {
    pub stiffness: f32,
    pub damping: f32,
    pub mass: f32,
    pub precision: f32,
}

impl SpringConfig {
    /// Crisp interactive control response (buttons, switches).
    pub const SNAPPY: Self = Self {
        stiffness: 440.0,
        damping: 26.0,
        mass: 1.0,
        precision: 0.0008,
    };

    /// Expressive bouncy spring for extreme tactile feedback.
    pub const BOUNCY: Self = Self {
        stiffness: 340.0,
        damping: 16.5,
        mass: 1.0,
        precision: 0.0008,
    };

    /// Smooth fluid glide for navigation pills, tabs, and theme morphs.
    pub const FLUID: Self = Self {
        stiffness: 210.0,
        damping: 22.0,
        mass: 1.0,
        precision: 0.0008,
    };

    /// Slow ambient crossfade for wallpapers, blur, and lighting.
    pub const GENTLE: Self = Self {
        stiffness: 120.0,
        damping: 20.0,
        mass: 1.0,
        precision: 0.001,
    };

    pub fn scaled(self, intensity: f32) -> Self {
        let factor = intensity.clamp(0.4, 1.6);
        // Higher intensity lowers damping slightly for livelier overshoot while keeping stability.
        let damping_scale = (1.15 - (factor - 1.0) * 0.35).clamp(0.68, 1.35);
        Self {
            stiffness: self.stiffness * factor,
            damping: self.damping * damping_scale,
            mass: self.mass,
            precision: self.precision,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Spring {
    pub value: f32,
    pub target: f32,
    pub velocity: f32,
    pub config: SpringConfig,
}

impl Spring {
    pub fn new(initial: f32, config: SpringConfig) -> Self {
        Self {
            value: initial,
            target: initial,
            velocity: 0.0,
            config,
        }
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    pub fn impulse(&mut self, delta_velocity: f32) {
        self.velocity += delta_velocity;
    }

    pub fn snap(&mut self, value: f32) {
        self.value = value;
        self.target = value;
        self.velocity = 0.0;
    }

    pub fn is_settled(&self) -> bool {
        (self.target - self.value).abs() < self.config.precision
            && self.velocity.abs() < self.config.precision * 4.0
    }

    /// Advances the spring using sub-stepped semi-implicit Euler integration.
    /// Returns true if the spring moved during this frame.
    pub fn step(&mut self, dt_secs: f32, intensity: f32) -> bool {
        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
            return false;
        }

        let cfg = self.config.scaled(intensity);
        let dt = dt_secs.clamp(0.0001, 0.05);
        let max_substep = 1.0 / 240.0;
        let steps = ((dt / max_substep).ceil() as u32).max(1);
        let h = dt / steps as f32;

        for _ in 0..steps {
            let force = -cfg.stiffness * (self.value - self.target);
            let damping_force = -cfg.damping * self.velocity;
            let accel = (force + damping_force) / cfg.mass;
            self.velocity += accel * h;
            self.value += self.velocity * h;
        }

        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_converges_cleanly_to_target() {
        let mut s = Spring::new(0.0, SpringConfig::BOUNCY);
        s.set_target(1.0);
        for _ in 0..240 {
            s.step(1.0 / 60.0, 1.15);
        }
        assert!(s.is_settled());
        assert!((s.value - 1.0).abs() < 0.002);
    }

    #[test]
    fn bouncy_spring_exhibits_overshoot() {
        let mut s = Spring::new(0.0, SpringConfig::BOUNCY);
        s.set_target(1.0);
        let mut peak = 0.0_f32;
        for _ in 0..90 {
            s.step(1.0 / 60.0, 1.2);
            peak = peak.max(s.value);
        }
        assert!(peak > 1.02, "expected lively spring overshoot, got {peak}");
    }
}
