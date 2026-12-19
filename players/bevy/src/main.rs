// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! Tellforge measurement player A: Bevy with only glTF, animation and 3D drawing turned on.
//! Loads the Fl0wers map and N walking Sculta-TR/kımıltı robots, logs "rr-ready" and "rr-fps N".

use bevy::asset::AssetMetaCheck;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy::world_serialization::WorldAssetRoot;

#[derive(Resource)]
struct Walk {
    gltf: Handle<Gltf>,
    graph: Option<(Handle<AnimationGraph>, AnimationNodeIndex)>,
    spawned: bool,
}

#[derive(Resource, Default)]
struct Fps {
    frames: u32,
    since: f64,
    ready: bool,
}

fn query(key: &str) -> Option<String> {
    web_sys::window()
        .and_then(|w| w.location().search().ok())
        .and_then(|q| q.split(['?', '&']).find_map(|kv| kv.strip_prefix(key).map(str::to_string)))
}

/// Camera: far over the whole map, or `near=1` close to the first robot.
fn camera() -> Transform {
    if query("near=").is_some() {
        Transform::from_xyz(-52.0, 10.0, -36.0).looking_at(Vec3::new(-54.0, 1.0, -58.0), Vec3::Y)
    } else {
        Transform::from_xyz(0.0, 140.0, 220.0).looking_at(Vec3::ZERO, Vec3::Y)
    }
}

fn walkers() -> usize {
    web_sys::window()
        .and_then(|w| w.location().search().ok())
        .and_then(|q| q.split(['?', '&']).find_map(|kv| kv.strip_prefix("n=").map(str::to_string)))
        .and_then(|n| n.parse().ok())
        .unwrap_or(1)
}

fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        canvas: Some("#rr".into()),
                        fit_canvas_to_parent: true,
                        ..default()
                    }),
                    ..default()
                })
                .set(AssetPlugin { meta_check: AssetMetaCheck::Never, ..default() }),
        )
        .init_resource::<Fps>()
        .add_systems(Startup, setup)
        .add_systems(Update, (spawn_walkers, start_animation, fps))
        .run();
}

fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn(WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset("map.glb"))));
    commands.insert_resource(Walk { gltf: assets.load("walker.glb"), graph: None, spawned: false });
    commands.spawn((Camera3d::default(), Tonemapping::None, camera()));
    commands.spawn((
        DirectionalLight { illuminance: 8000.0, ..default() },
        Transform::from_xyz(50.0, 120.0, 80.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

fn spawn_walkers(
    mut commands: Commands,
    mut walk: ResMut<Walk>,
    gltfs: Res<Assets<Gltf>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    if walk.spawned {
        return;
    }
    let Some(g) = gltfs.get(&walk.gltf) else { return };
    let (graph, node) = AnimationGraph::from_clip(g.animations[0].clone());
    walk.graph = Some((graphs.add(graph), node));
    let n = walkers();
    let side = (n as f32).sqrt().ceil() as usize;
    for i in 0..n {
        let (x, z) = ((i % side) as f32 * 16.0 - 60.0, (i / side) as f32 * 16.0 - 60.0);
        commands.spawn((WorldAssetRoot(g.scenes[0].clone()), Transform::from_xyz(x, 0.0, z)));
    }
    walk.spawned = true;
}

fn start_animation(
    mut commands: Commands,
    walk: Res<Walk>,
    mut players: Query<(Entity, &mut AnimationPlayer), Added<AnimationPlayer>>,
) {
    let Some((graph, node)) = &walk.graph else { return };
    for (e, mut p) in &mut players {
        p.play(*node).repeat();
        commands.entity(e).insert(AnimationGraphHandle(graph.clone()));
    }
}

fn fps(mut fps: ResMut<Fps>, time: Res<Time>, players: Query<&AnimationPlayer>) {
    let now = time.elapsed_secs_f64();
    if !fps.ready {
        if !players.is_empty() {
            fps.ready = true;
            fps.since = now;
            info!("rr-ready walkers={}", players.iter().count());
        }
        return;
    }
    fps.frames += 1;
    if now - fps.since >= 1.0 {
        info!("rr-fps {:.1}", fps.frames as f64 / (now - fps.since));
        fps.frames = 0;
        fps.since = now;
    }
}
