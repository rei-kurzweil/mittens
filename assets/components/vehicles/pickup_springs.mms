// The springs the pickup rides on: one per wheel, following the ground.
// Softer: a lower FREQUENCY. Bouncier: a lower DAMPING.
let FREQUENCY=1.6
let DAMPING=0.4
// How far a wheel rises into its arch, and drops over a hole or a ledge.
let RISE=0.20
let DROP=0.12
// Slightly more than the tyre's radius, as its tread stands proud of it.
let RADIUS=0.32
let HUB=0.34
// Axle places in the truck's frame (see pickup-model-schema.md), its left and
// right wheels taken as equally far out so it stands level.
let FRONT=-0.631
let REAR=1.830
let HALF_TRACK=0.72

// springs.draw(corner, wheel, coil, length) has the spring at "fl", "fr",
// "rl" or "rr" move the model's wheel and squeeze its coil.
export fn pickup_springs() -> any {
    let places=[
        {corner="fl", x=-HALF_TRACK, z=FRONT},
        {corner="fr", x=HALF_TRACK, z=FRONT},
        {corner="rl", x=-HALF_TRACK, z=REAR},
        {corner="rr", x=HALF_TRACK, z=REAR},
    ]
    let springs={}
    let root=T {name="pickup_springs"}
    fn add(place: any) {
        let spring=Spring.ground(RADIUS).travel(RISE,DROP).bounce(FREQUENCY,DAMPING) {name="pickup_spring_"+place.corner}
        let mount=T.position(place.x,HUB,place.z) {name="pickup_spring_mount_"+place.corner spring}
        root.attach(mount)
        springs[place.corner]=spring
    }
    for place in places {add(place)}
    fn draw(corner: str, wheel: any, coil: any, length: f32) {
        let spring=springs[corner]
        spring.draw(wheel,coil,length)
    }
    return {root=root, draw=draw}
}
