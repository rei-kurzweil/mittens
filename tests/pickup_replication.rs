use mittens_engine::engine::{
    Universe,
    ecs::{
        EventSignal, SignalEmitter, World, component::ReplicatedComponent,
        system::TransformSystem,
    },
};

#[test]
fn client_can_mount_and_drive_after_following_a_parked_pickup() {
    let sockets = [0, 1].map(|_| std::net::UdpSocket::bind("127.0.0.1:0").unwrap());
    let ports = sockets.each_ref().map(|s| s.local_addr().unwrap().port());
    drop(sockets);
    // The trucks' motion travels on the session's own connection.
    let session = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let address = session.local_addr().unwrap().to_string();
    drop(session);
    let mut peers = [0, 1].map(|i| {
        let mut u = Universe::new(World::default());
        let source = r##"
            import { radio_morning_road } from "../assets/components/radio_morning_road.mms"
            import { sakura_pickup_fleet } from "../assets/components/vehicles/sakura_pickup_fleet.mms"
            let net = MultiplayerSession.ROLE("ADDRESS") {}
            net
            let road = radio_morning_road({ track_z = 30.0 platform_top = 4.01 halt_x0 = -119.0 halt_x1 = -90.0 })
            road.root
            let socket = UdpSocket.bind("127.0.0.1:PORT") {}
            socket
            let fleet = sakura_pickup_fleet(socket, RANK, null, 0.0, true, null, {
             slots = [{ x = 7.0 y = 0.0 z = 10.5 yaw = Math.pi / 2.0 }]
            })
            fleet.root
            let player=T.position(6.18,1.05,11.65) { name="local_root" }
            player
            let rider=Rider.anchor(player).movement_root(player) {name="test_rider"}
            player.attach(rider)
            let group=T {name="control"}
            group
            fleet.connect(group,"127.0.0.1:OTHER")
            on(group,"DataEvent",fn(event){
             let truck=fleet.truck_at(0).truck
             truck.set_powered(true)
             truck.drive_command(1,0,false)
            })
            "##
            .replace("ROLE", ["host", "join"][i])
            .replace("ADDRESS", &address)
            .replace("PORT",&ports[i].to_string())
            .replace("OTHER",&ports[1-i].to_string())
            .replace("RANK",&(i+1).to_string());
        u.load_mms_source_at_path(&source,"examples/_pickup_replication.mms").unwrap();
        u
    });
    // Let the client follow for a while before mounting.
    let mut received = false;
    let mut following_frames = 0;
    for frame in 0..600 {
        if received {
            following_frames += 1;
        }
        for (i, u) in peers.iter_mut().enumerate() {
            let named = |label: &str| {
                u.world
                    .all_components()
                    .find(|&id| u.world.component_label(id) == Some(label))
                    .unwrap()
            };
            let truck = named("pickup_truck");
            let control = named("control");
            if following_frames == 75 && i == 1 {
                let rider = named("test_rider");
                assert!(u.systems.attachment.try_mount_from_hit(
                    &mut u.world,
                    rider,
                    truck,
                    &mut u.systems.rx
                ));
            }
            if following_frames == 80 && i == 1 {
                u.command_queue.push_event(
                    control,
                    EventSignal::DataEvent {
                        name: "go".into(),
                        payload: None,
                    },
                );
            }
            u.update(1. / 30., &Default::default());
            let p = TransformSystem::world_position(&u.world, truck).unwrap();
            assert!(
                p[1] > -0.1,
                "frame {frame}, peer {i} fell through the deck at {p:?}"
            );
            // Connected: the host's truck, which the client only follows.
            let shared = named("pickup_shared");
            let mine = u
                .world
                .get_component_by_id_as::<ReplicatedComponent>(shared)
                .unwrap()
                .is_mine;
            if i == 1 && !mine {
                received = true;
            }
            if following_frames == 220 {
                assert!(
                    p[0] < -15. && p[1] > 0.,
                    "peer {i} failed to climb the road: {p:?}"
                );
                assert_eq!(mine, i == 1, "whoever drives it owns it");
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
        if following_frames == 220 {
            return;
        }
    }
    panic!("the client never followed the host's pickup");
}
