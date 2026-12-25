use super::*;

#[test]
fn each_unit_is_said_in_words_with_a_spoken_minus_and_a_singular_one() {
    assert_eq!(parameter_value("62", Unit::Percent), "62 percent");
    assert_eq!(
        parameter_value("-3.5", Unit::Decibels),
        "\u{2212}3.5 decibels"
    );
    assert_eq!(parameter_value("1", Unit::Decibels), "1 decibel");
    assert_eq!(parameter_value("0.25", Unit::Seconds), "0.25 seconds");
    assert_eq!(parameter_value("1", Unit::Seconds), "1 second");
    assert_eq!(parameter_value("440", Unit::Hertz), "440 hertz");
    assert_eq!(parameter_value("-1", Unit::Cents), "\u{2212}1 cent");
    assert_eq!(parameter_value("2", Unit::Octaves), "2 octaves");
    assert_eq!(parameter_value("1.125", Unit::Beats), "1.125 beats");
    assert_eq!(parameter_value("0.5", Unit::None), "0.5");
}

#[test]
fn a_channel_says_its_number_where_its_name_is_shared_or_the_views_own() {
    let channels = channels(&["Lead", "Bass", "lead", "Master", "Insert 2", "Send A"]);
    let says: Vec<bool> = channels
        .iter()
        .map(|channel| channel.says_its_number)
        .collect();
    assert_eq!(says, [true, false, true, true, true, true]);
    assert_eq!(
        strip_control_name(channels[1], StripControl::Pan),
        "Bass pan"
    );
    assert_eq!(
        strip_control_name(channels[1], StripControl::Send(0)),
        "Bass send A"
    );
    assert_eq!(
        strip_control_name(channels[2], StripControl::Gain),
        "lead, channel 3, gain"
    );
    assert_eq!(
        strip_control_name(channels[3], StripControl::Mute),
        "Master, channel 4, mute"
    );
    assert_eq!(
        channel_button_name(channels[0]),
        "Lead, channel 1, show inserts"
    );
}

#[test]
fn an_effects_controls_are_named_for_where_they_are_drawn() {
    let delay = EffectPlace::Insert {
        slot: 1,
        effect: EffectType::Delay,
    };
    assert_eq!(
        effect_control_name(delay, EffectControl::WetMix),
        "Insert 2, Delay, wet mix"
    );
    assert_eq!(
        effect_control_name(delay, EffectControl::DelayMode),
        "Insert 2, Delay, mode"
    );
    assert_eq!(delay_modes_menu(delay), "Insert 2 delay modes");
    let reverb = EffectPlace::Send {
        bus: 0,
        effect: EffectType::Reverb,
    };
    assert_eq!(
        effect_control_name(reverb, EffectControl::RoomSize),
        "Send A, Reverb, room size"
    );
    assert_eq!(
        effect_control_name(EffectPlace::Pad { pad: 2 }, EffectControl::WetMix),
        "Pad 3 effect, wet mix"
    );
    let own_delay = EffectPlace::Patch {
        effect: EffectType::Delay,
    };
    assert_eq!(
        effect_control_name(own_delay, EffectControl::DelayTime),
        "Delay time"
    );
    assert_eq!(
        effect_control_name(own_delay, EffectControl::DelayMode),
        "Delay mode"
    );
    assert_eq!(
        effect_control_name(own_delay, EffectControl::WetMix),
        "Delay wet mix"
    );
    assert_eq!(
        effect_control_name(
            EffectPlace::Patch {
                effect: EffectType::Waveshaper
            },
            EffectControl::Drive
        ),
        "Waveshaper drive"
    );
}

#[test]
fn insert_commands_and_folds_name_the_insert_by_slot_and_effect() {
    assert_eq!(
        move_insert(1, EffectType::Delay, false),
        "Move insert 2, Delay, earlier"
    );
    assert_eq!(
        move_insert(1, EffectType::Delay, true),
        "Move insert 2, Delay, later"
    );
    assert_eq!(
        remove_insert(1, EffectType::Delay),
        "Remove insert 2, Delay"
    );
    assert_eq!(
        insert_fold(1, EffectType::Delay, true),
        "Insert 2, Delay, shown"
    );
    assert_eq!(send_fold(1, None, false), "Send B, no effect, hidden");
}

#[test]
fn the_views_sentences_say_what_changed() {
    assert_eq!(mute_changed("Lead", true), "Lead muted.");
    assert_eq!(mute_changed("Lead", false), "Lead unmuted.");
    assert_eq!(
        channel_chosen("Lead", 1, 6, 2),
        "Lead, channel 1 of 6. 2 inserts."
    );
    assert_eq!(
        channel_chosen("Lead", 1, 6, 0),
        "Lead, channel 1 of 6. No inserts."
    );
    assert_eq!(
        insert_added(EffectType::Delay, 2, 4),
        "Added Delay as insert 3 of 4."
    );
    assert_eq!(
        insert_moved(EffectType::Delay, 0, 3),
        "Delay is now insert 1 of 3."
    );
    assert_eq!(
        insert_removed(1, EffectType::Delay, 2, false),
        "Removed insert 2, Delay. 2 inserts left."
    );
    assert_eq!(
        insert_removed(1, EffectType::Delay, 2, true),
        "Removed insert 2, Delay. 2 inserts left. Its automation stays and drives \
         nothing."
    );
    assert_eq!(
        send_effect_chosen(0, Some(EffectType::Reverb)),
        "Send A effect: Reverb."
    );
    assert_eq!(send_effect_chosen(0, None), "Send A has no effect.");
    assert_eq!(sample_rate_chosen(48_000), "Sample rate 48000 hertz.");
}

#[test]
fn a_levels_reading_says_peaks_and_clipping_or_why_there_is_none() {
    assert_eq!(
        levels_reading(Reading::NothingPlayed),
        "Nothing played yet."
    );
    assert_eq!(
        levels_reading(Reading::TracksChanged),
        "Nothing rendered since the tracks changed."
    );
    let half = 10_f32.powf(-6.2 / 20.0);
    assert_eq!(
        levels_reading(Reading::Peaks {
            peaks: [half, half],
            clipped_frames: 0
        }),
        "Peak \u{2212}6.2 decibels. No clipping in the last render."
    );
    assert_eq!(
        levels_reading(Reading::Peaks {
            peaks: [10_f32.powf(-0.1 / 20.0), 10_f32.powf(0.3 / 20.0)],
            clipped_frames: 412
        }),
        "Peak \u{2212}0.1 decibels left, +0.3 right. Clipped, 412 frames in the last render."
    );
    assert_eq!(
        levels_name(
            "Lead levels",
            Reading::Peaks {
                peaks: [0.0; 2],
                clipped_frames: 0
            }
        ),
        "Lead levels: Peak minus infinity decibels. No clipping in the last render."
    );
}
