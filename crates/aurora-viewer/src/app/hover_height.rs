use super::App;
use crate::world::hover_height::Posture;

impl App {
    pub(super) fn update_hover_height(&mut self) {
        if self.demo {
            let mode = std::env::var("AURORA_DEMO_HOVER_HEIGHT").ok();
            if let Some(region) = self.world.main_region.and_then(|handle| self.world.regions.get_mut(&handle)) {
                region.avatar_hover_height = mode.as_deref() != Some("unsupported");
                // Demo commands are intercepted by App::send, never HTTP.
                if !region.caps.contains_key("AgentPreferences") {
                    std::sync::Arc::make_mut(&mut region.caps).insert("AgentPreferences".into(), String::new());
                }
            }
            if let Some(mode) = mode.as_deref() {
                crate::demo::auto_hover::tick(&mut self.world, &mut self.scene, self.frame_count, mode);
                if self.frame_count == 600 {
                    self.hover_height_ui.open = true;
                    self.panels.chat = false;
                    self.panels.people = false;
                    self.panels.perf = false;
                    self.settings.camera.hover_affects_camera = mode == "camera";
                    if mode.starts_with("auto-") {
                        self.settings.auto_hover_height = mode != "auto-static-off";
                        self.settings.auto_hover_offset = 0.0;
                        // Frame the feet after login has reset the camera.
                        self.camera.demo_orbit(0.0, 0.3, Some(5.0), &self.settings.camera);
                    }
                    if let Ok(value) = mode.parse::<f32>() {
                        self.world.hover_height.preview(value);
                        self.world.hover_height.commit();
                    }
                }
                if mode == "auto-offset" {
                    match self.frame_count {
                        700 => self.settings.auto_hover_offset = 0.05,
                        860 => self.settings.auto_hover_offset = -0.03,
                        _ => {}
                    }
                }
                if mode == "auto-state" {
                    match self.frame_count {
                        700 | 840 => {
                            self.settings.auto_hover_height = false;
                            self.world.hover_height.preview(0.0);
                            self.world.hover_height.commit();
                        }
                        740 | 880 => self.settings.auto_hover_height = true,
                        _ => {}
                    }
                }
                // A separate ground height, then the sit shortcut: the avatar
                // floats 0.5 m above its ground pose, and stands back at 0.
                if mode == "sit-ground" {
                    match self.frame_count {
                        600 => {
                            self.world.hover_height.set_separate(Posture::OnGround, true);
                            self.world.hover_height.preview_seated(Posture::OnGround, 0.5);
                            self.world.hover_height.commit_seated(Posture::OnGround);
                            self.camera.demo_orbit(1.0, 0.3, Some(5.0), &self.settings.camera);
                        }
                        660 | 900 => self.sit_stand_shortcut(),
                        _ => {}
                    }
                }
                // An own crouching height of -0.3 m, then the real crouch key:
                // held from 660 to 900 (tapped twice with the crouch toggle).
                if mode == "crouch" {
                    let key = crate::keybinds::Input::key(winit::keyboard::KeyCode::PageDown);
                    let toggle = self.settings.crouch_toggle;
                    match self.frame_count {
                        600 => {
                            self.world.hover_height.set_separate(Posture::Crouching, true);
                            self.world.hover_height.preview_seated(Posture::Crouching, -0.3);
                            self.world.hover_height.commit_seated(Posture::Crouching);
                            self.camera.demo_orbit(1.0, 0.3, Some(5.0), &self.settings.camera);
                        }
                        660 | 900 => {
                            if !toggle && self.frame_count == 900 {
                                self.down.remove(&key);
                            } else {
                                self.down.insert(key);
                            }
                        }
                        662 | 902 if toggle => {
                            self.down.remove(&key);
                        }
                        _ => {}
                    }
                }
                if matches!(mode, "cycle" | "camera") {
                    match self.frame_count {
                        720 => self.world.hover_height.preview(0.4),
                        780 => self.world.hover_height.commit(),
                        960 => {
                            self.world.hover_height.preview(0.0);
                            self.world.hover_height.commit();
                        }
                        _ => {}
                    }
                }
            }
        }
        let crouch_sent = std::mem::take(&mut self.crouch_sent);
        self.world.hover_height.set_crouch_glide(self.settings.crouch_hover_glide);
        let agent = &self.world.agent;
        let walking = !agent.flying;
        let airborne = self.world.animations.get(&self.world.agent_id).is_some_and(|playing| {
            playing.iter().any(|a| {
                matches!(
                    crate::ao::State::from_motion(a.id),
                    Some(crate::ao::State::Falling | crate::ao::State::Jumping | crate::ao::State::PreJumping)
                )
            })
        });
        // Without its own height a crouch is no posture: nothing to glide,
        // send or show (the window stays on its tab).
        let crouching = self.world.hover_height.seated(Posture::Crouching).separate
            && crate::world::hover_height::crouching(crouch_sent, walking, airborne, self.world.script_controls.down_grabbed());
        self.world
            .hover_height
            .set_posture(Posture::of(agent.ground_sit, agent.seated, crouching));
        let region = self.world.hover_height_target();
        if let Some(command) = self.world.hover_height.next_update(region) {
            self.send(command);
        }
    }
}
