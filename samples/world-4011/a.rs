use crate::b::foo;

pub fn caller() {
    foo();
}

pub fn bar() {
    foo();
    unique_n();
    collision();
}
