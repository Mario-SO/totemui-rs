//! What readouts of many values say.

use gpui::TestAppContext;
use totemui::{
    Curve, Heatmap, HeatmapOm, HeatmapRow, Interval, Spectrum, SpectrumOm, Waveform, prelude::*,
};

use crate::support::{Hands, mount};

#[gpui::test]
fn a_heatmap_is_a_table_of_values(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        let rows = [
            HeatmapRow::new("mon", "MON", [0.0, 50.0]),
            HeatmapRow::new("tue", "TUE", [f64::NAN]),
        ];
        Heatmap::new("Traffic", rows, ["00", "12"])
            .format(|value| format!("{value}%"))
            .om(HeatmapOm::none().key(true))
            .id("traffic")
    });
    assert_eq!(cx.aria("Traffic")["role"], "Table");
    assert_eq!(cx.aria("12")["role"], "ColumnHeader");
    assert_eq!(cx.aria("MON 12: 50%")["role"], "Cell");
    // Both a gap in the values and a missing one.
    cx.aria("TUE 00: No data");
    cx.aria("TUE 12: No data");
}

#[gpui::test]
#[should_panic(expected = "Heatmap")]
fn a_heatmap_names_itself_when_its_bounds_are_reversed(cx: &mut TestAppContext) {
    mount(cx, |_, _| Heatmap::new("Traffic", [], ["00"]).range(1, 0));
}

#[gpui::test]
fn a_waveform_says_how_long_it_is(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        Waveform::new([0.0, 0.5, -1.0])
            .duration(60)
            .position(24.0)
            .selection(Interval::new(12.0, 36.0))
            .trailing(|reading, _, _| totemui::Label::new(reading.peak.to_string()).id("peak"))
            .id("clip")
    });
    assert_eq!(cx.aria("Waveform, 01:00, at 00:24")["role"], "Image");
    cx.aria("1");
}

#[gpui::test]
#[should_panic(expected = "Waveform")]
fn a_waveform_names_itself_when_it_has_no_duration(cx: &mut TestAppContext) {
    mount(cx, |_, _| Waveform::new([]).duration(0));
}

#[gpui::test]
fn a_spectrum_names_its_peak(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        Spectrum::new([10.0, 20.0, 90.0, 40.0])
            .span((100.0, 400.0))
            .om(SpectrumOm::new().axis(true).waterfall([[5.0, 60.0]]))
            .id("spectrum")
    });
    assert_eq!(cx.aria("Spectrum, peak 90 at 300")["role"], "Image");
    let cx = mount(cx, |_, _| Spectrum::new([f64::NAN]).id("spectrum"));
    cx.aria("Spectrum, no samples");
}

#[gpui::test]
#[should_panic(expected = "Spectrum: A log curve requires min > 0")]
fn a_spectrum_names_itself_when_a_log_curve_starts_at_zero(cx: &mut TestAppContext) {
    mount(cx, |_, _| Spectrum::new([1.0, 2.0]).curve(Curve::Log));
}
