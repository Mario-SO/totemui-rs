//! What the readouts that label something say.

use gpui::TestAppContext;
use totemui::{
    Callout, CalloutAccent, CalloutOm, DataTag, DataTagOm, DataTagState, FrequencyTag,
    FrequencyTagOm, FrequencyTagState, Label, Part, prelude::*,
};

use crate::support::{Hands, mount};

#[gpui::test]
fn a_data_tag_reads_its_title_and_value(cx: &mut TestAppContext) {
    for state in [
        DataTagState::Selected,
        DataTagState::Idle,
        DataTagState::Pinned,
    ] {
        let cx = mount(cx, move |_, _| {
            DataTag::new("IDEA 05").value(85).state(state).id("tag")
        });
        assert_eq!(cx.aria("IDEA 05 85")["role"], "Label");
    }
    mount(cx, |_, _| {
        DataTag::new("IDEA 05").om(DataTagOm::none()).id("tag")
    })
    .aria("IDEA 05");
}

#[gpui::test]
fn a_data_tag_takes_a_value_of_your_own(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        let own = Part::custom(|reading: &totemui::DataTagReading, _, _| {
            Label::new(format!("{:?}", reading.state)).id("own")
        });
        DataTag::new("IDEA 05").om(DataTagOm::new().value(own))
    });
    cx.aria("Selected");
}

#[gpui::test]
fn a_frequency_tag_reads_its_frequency(cx: &mut TestAppContext) {
    for state in [
        FrequencyTagState::Selected,
        FrequencyTagState::Idle,
        FrequencyTagState::Live,
    ] {
        let cx = mount(cx, move |_, _| {
            FrequencyTag::new("120.10")
                .state(state)
                .om(FrequencyTagOm::none())
                .id("tag")
        });
        assert_eq!(cx.aria("120.10")["role"], "Label");
    }
}

#[gpui::test]
fn a_callout_reads_the_lines_it_shows(cx: &mut TestAppContext) {
    let callout = || {
        Callout::new("SIG 35", "SNR -7")
            .third("DUR 6.9s")
            .accent(CalloutAccent::Signal)
            .id("callout")
    };
    mount(cx, move |_, _| callout()).aria("SIG 35, SNR -7, DUR 6.9s");
    let short = move || Callout::new("SIG 35", "SNR -7").third("DUR 6.9s");
    mount(cx, move |_, _| short().om(CalloutOm::none()).id("callout")).aria("SIG 35, SNR -7");
}

#[gpui::test]
fn a_callout_takes_a_line_of_your_own(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        let label = Part::with(|line: Label| line.id("line"));
        Callout::new("SIG 35", "SNR -7")
            .third("DUR 6.9s")
            .om(CalloutOm::new().third(label))
    });
    cx.aria("DUR 6.9s");
}
