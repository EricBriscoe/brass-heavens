//! A player page's fetched saves, after the admin has left the page (its owner is disposed): an
//! answer that arrives late, or the next fetch of a fast replay, must not panic the dashboard.

use brass_admin::player::Saves;
use leptos::prelude::Owner;
use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

#[test]
fn the_saves_of_a_closed_page_are_gone_without_a_panic() {
    let owner = Owner::new();
    let saves = owner.with(Saves::new);
    owner.cleanup(); // the admin went back to the list
    assert_eq!(saves.cached("snap-1"), None);
    let mut get = pin!(saves.get("snap-2"));
    let polled = get.as_mut().poll(&mut Context::from_waker(Waker::noop()));
    assert!(
        matches!(polled, Poll::Ready(Err(_))),
        "a closed page fetches nothing"
    );
}
