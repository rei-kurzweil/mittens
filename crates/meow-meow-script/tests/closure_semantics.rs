//! Closures capture variables by reference, blocks hoist their declarations,
//! loops bind a fresh variable per iteration, and a call never sees its
//! caller's variables (docs/task/meowbyte.md, step 3).
//!
//! Every script runs on both evaluators, the tree walker and the meowbyte VM.
use meow_meow_script::vm::Vm;
use meow_meow_script::{Hostless, Runtime, Value};

fn run(source: &str) {
    let runtime = Runtime::standard();
    let mut session = runtime.session(Hostless);
    if let Err(error) = session.eval(source) {
        panic!("tree walker: {error:?}\n--- source ---{source}");
    }
    if let Err(error) = Vm::new().eval(source) {
        panic!("vm: {error}\n--- source ---{source}");
    }
}

/// `expression`'s value after `source`, from both evaluators (they must agree).
fn value_of(source: &str, expression: &str) -> Option<Value> {
    let runtime = Runtime::standard();
    let mut session = runtime.session(Hostless);
    session.eval(source).unwrap();
    let walked = session.eval(expression).unwrap().value;
    let mut vm = Vm::new();
    vm.eval(source).unwrap_or_else(|error| panic!("vm: {error}"));
    let compiled = vm.eval(expression).unwrap_or_else(|error| panic!("vm: {error}"));
    assert_eq!(compiled, walked, "the VM and the tree walker disagree on {expression}");
    walked
}

#[test]
fn a_closure_write_to_a_captured_variable_persists() {
    run(r#"
        let count = 0
        fn bump() { count = count + 1 }
        bump()
        bump()
        assert(count == 2, "both writes persist")
    "#);
}

#[test]
fn a_closure_reads_the_current_value_not_the_value_at_creation() {
    run(r#"
        let x = 1
        let read = fn() { return x }
        x = 5
        assert(read() == 5, "reads the live value")
    "#);
}

#[test]
fn two_closures_share_one_variable() {
    run(r#"
        let total = 0
        fn add(n) { total = total + n }
        fn get() { return total }
        add(2)
        add(3)
        assert(get() == 5, "add and get see the same variable")
    "#);
}

#[test]
fn a_returned_closure_keeps_its_own_state_across_calls() {
    run(r#"
        fn counter() {
            let n = 0
            return fn() {
                n = n + 1
                return n
            }
        }
        let c = counter()
        c()
        assert(c() == 2, "state persists between calls")
        let d = counter()
        assert(d() == 1, "each counter has its own n")
    "#);
}

#[test]
fn closures_made_in_a_loop_keep_their_own_iteration_values() {
    run(r#"
        let by_binding = []
        let by_let = []
        for i in [1, 2, 3] {
            let tenfold = i * 10
            by_binding.push(fn() { return i })
            by_let.push(fn() { return tenfold })
        }
        let seen = []
        for f in by_binding { seen.push(f()) }
        for f in by_let { seen.push(f()) }
        assert(seen[0] == 1 && seen[1] == 2 && seen[2] == 3, "loop binding per iteration")
        assert(seen[3] == 10 && seen[4] == 20 && seen[5] == 30, "loop let per iteration")
    "#);
}

#[test]
fn a_function_can_call_one_declared_later_in_its_block() {
    run(r#"
        fn first() { return second() + 1 }
        assert(first() == 3, "second is hoisted")
        fn second() { return 2 }
    "#);
}

#[test]
fn hoisted_functions_can_be_mutually_recursive() {
    run(r#"
        fn is_even(n) {
            if n == 0 { return true }
            return is_odd(n - 1)
        }
        fn is_odd(n) {
            if n == 0 { return false }
            return is_even(n - 1)
        }
        assert(is_even(10), "10 is even")
        assert(is_odd(7), "7 is odd")
    "#);
}

#[test]
fn a_local_function_can_call_itself() {
    run(r#"
        fn outer() {
            fn fact(n) {
                if n <= 1 { return 1 }
                return n * fact(n - 1)
            }
            return fact(5)
        }
        assert(outer() == 120, "recursive local fn")
    "#);
}

#[test]
fn a_function_declared_before_a_let_sees_it_once_the_let_runs() {
    run(r#"
        fn read_later() { return later }
        let later = 3
        assert(read_later() == 3, "the hoisted let's value")
    "#);
}

#[test]
fn a_hoisted_let_does_not_hide_an_outer_variable_before_it_runs() {
    run(r#"
        let x = 1
        let seen = 0
        if true {
            seen = x
            let x = 2
            assert(x == 2, "inner x after its let")
        }
        assert(seen == 1, "the outer x until the inner let ran")
        assert(x == 1, "the outer x is untouched")
    "#);
}

#[test]
fn a_call_does_not_see_its_callers_variables() {
    // Before this change a name missing from the closure fell back to the
    // caller's scopes, so helper() returned the caller's 42.
    let value = value_of(
        r#"
        fn helper() { return secret }
        fn caller() {
            let secret = 42
            return helper()
        }
    "#,
        "caller()",
    );
    assert_ne!(value, Some(Value::Number(42.0)));
}

#[test]
fn functions_in_a_session_see_later_evaluations_of_their_variables() {
    let runtime = Runtime::standard();
    let mut session = runtime.session(Hostless);
    session
        .eval("let level = 1\nfn current() { return level }")
        .unwrap();
    session.eval("level = 4").unwrap();
    assert_eq!(
        session.eval("current()").unwrap().value,
        Some(Value::Number(4.0))
    );
    let mut vm = Vm::new();
    vm.eval("let level = 1\nfn current() { return level }").unwrap();
    vm.eval("level = 4").unwrap();
    assert_eq!(vm.eval("current()").unwrap(), Some(Value::Number(4.0)));
}

#[test]
fn a_function_captures_the_type_names_its_record_types_use() {
    // Type tags are bindings imported from "types"; a record type inside a
    // function body must capture them like any other name.
    let value = value_of(
        r#"
        import { f32, vec2 } from "types"
        fn schema() { return { progress: f32, direction: vec2 } }
    "#,
        "schema()",
    );
    assert!(matches!(value, Some(Value::RecordType(_))), "{value:?}");
}
