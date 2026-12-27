#![forbid(unsafe_code)]
use rapier2d_f64 as engine;

fn xy(x: Real, y: Real) -> Vector {
    Vector::new(x, y)
}

fn block(x: Real, y: Real) -> ColliderBuilder {
    ColliderBuilder::cuboid(x, y)
}

fn hinge() -> RevoluteJointBuilder {
    RevoluteJointBuilder::new()
}

fn rotation_parts(body: &RigidBody) -> ([Real; 2], [Real; 1]) {
    let r = body.rotation();
    ([r.re, r.im], [body.angvel()])
}

include!("../runner.rs");
