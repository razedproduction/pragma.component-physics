#![forbid(unsafe_code)]
use rapier3d_f64 as engine;

fn xy(x: Real, y: Real) -> Vector {
    Vector::new(x, y, 0.0)
}

fn block(x: Real, y: Real) -> ColliderBuilder {
    ColliderBuilder::cuboid(x, y, x)
}

fn hinge() -> RevoluteJointBuilder {
    RevoluteJointBuilder::new(Vector::Z)
}

fn rotation_parts(body: &RigidBody) -> ([Real; 4], [Real; 3]) {
    (body.rotation().to_array(), body.angvel().to_array())
}

include!("../runner.rs");
