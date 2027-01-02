use super::draw::THINTRIANGLE_GUY;
use super::*;

fn map(scale: i32) -> Automap {
    let mut map = Automap::new();
    map.f_w = 320;
    map.f_h = 168;
    map.scale_mtof = scale;
    map.scale_ftom = fixed_div(FRACUNIT, scale);
    map.m_w = map.ftom(map.f_w);
    map.m_h = map.ftom(map.f_h);
    map.m_x2 = map.m_x + map.m_w;
    map.m_y2 = map.m_y + map.m_h;
    map
}

#[test]
fn the_constants_are_the_c_ones() {
    assert_eq!(INITSCALEMTOF, 13107);
    assert_eq!(M_ZOOMIN, 66846);
    assert_eq!(M_ZOOMOUT, 64250);
    assert_eq!(THINTRIANGLE_GUY[0], [[-32768, -45875], [65536, 0]]);
}

#[test]
fn a_line_outside_the_window_is_not_drawn() {
    let map = map(FRACUNIT);
    let far = 1000 * FRACUNIT;
    assert!(map
        .clip_mline(&[[far, far], [far + FRACUNIT, far]])
        .is_none());
    assert!(map.clip_mline(&[[-far, 0], [-far, far]]).is_none());
}

#[test]
fn a_line_across_the_window_is_cut_to_it() {
    let map = map(FRACUNIT);
    let y = 100 * FRACUNIT;
    let fl = map
        .clip_mline(&[[-50 * FRACUNIT, y], [500 * FRACUNIT, y]])
        .unwrap();
    assert_eq!((fl.a, fl.b), ((0, 68), (319, 68)));

    let mut fb = vec![0u8; 320 * 168];
    map.draw_fline(&mut fb, &fl, 7);
    assert_eq!(fb.iter().filter(|&&dot| dot == 7).count(), 320);
    assert!(fb[68 * 320..69 * 320].iter().all(|&dot| dot == 7));
}

#[test]
fn marks_go_round_after_ten() {
    let mut map = map(FRACUNIT);
    map.clear_marks();
    for _ in 0..11 {
        map.add_mark();
    }
    assert_eq!(map.markpointnum, 1);
    assert!(map.markpoints.iter().all(|mark| mark.0 != -1));
    map.clear_marks();
    assert!(map.markpoints.iter().all(|mark| mark.0 == -1));
}

#[test]
fn the_grid_has_a_line_at_each_block() {
    let unit = 128 * FRACUNIT;
    let lines = |low, size, origin| -> Vec<i32> { Automap::gridlines(low, size, origin).collect() };
    assert_eq!(lines(0, 2 * unit, 0), [0, unit]);
    assert_eq!(lines(1, 2 * unit, 0), [unit, 2 * unit]);
    // Left of the blocks the first line is left out, as in the
    // original.
    assert_eq!(lines(0, 2 * unit, 5 * FRACUNIT), [unit + 5 * FRACUNIT]);
    assert_eq!(lines(0, 0, 0), []);
}

#[test]
fn the_grid_ends_where_the_numbers_do() {
    let unit = 128 * FRACUNIT;
    let low = MAXINT - 2 * unit;
    let lines: Vec<i32> = Automap::gridlines(low, 2 * unit, low).collect();
    assert_eq!(lines, [low, low + unit]);
}

#[test]
fn a_line_of_any_length_is_cut() {
    // As long as lines can be on the screen's scale.
    let map = map(FRACUNIT);
    let ends = [i32::MIN, -FRACUNIT, 0, 100 * FRACUNIT, MAXINT];
    for a in ends.map(|x| ends.map(|y| [x, y])).concat() {
        for b in ends.map(|x| ends.map(|y| [x, y])).concat() {
            if let Some(fl) = map.clip_mline(&[a, b]) {
                let inside = |(x, y)| (0..320).contains(&x) && (0..168).contains(&y);
                assert!(inside(fl.a) && inside(fl.b), "{a:?} {b:?}");
            }
        }
    }
}
