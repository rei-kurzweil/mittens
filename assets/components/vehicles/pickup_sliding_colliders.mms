// Rounded chassis contact approximation using rotation-safe existing spheres.
// All zones correct the same vehicle root. They are its belly and bumpers:
// pickup_springs.mms holds it up, and their lowest point is 0.25 m off the
// ground so the wheels meet a bump first.
export fn pickup_sliding_colliders(truck) {
    return T {
        name="pickup_sliding_colliders"
        for index in range(3) {
            T.position(0,1.10,-0.70+index*1.25) {
                Zone.sphere(0.85) {
                    name="pickup_slide_chassis_"+index
                    Collidable.slide().movement_target(truck) {}
                }
            }
        }
        T.position(0,1.50,0.10) {
            Zone.sphere(0.60) {
                name="pickup_slide_cab"
                Collidable.slide().movement_target(truck) {}
            }
        }
    }
}
