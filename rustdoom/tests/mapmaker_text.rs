//! Reading the text of a map.

use rustdoom::mapmaker::text::Source;
use rustdoom::mapmaker::Point;

const ROOM: &str = "\
# A room with a pillar.
map e1m2
sector room
floor -8 floor4_8
ceiling 120 CEIL3_5   # low
wall STARTAN3
step STEP1
area 0,0 0,256 256,256 256,0
hole 96,96 160,96 160,160 96,160

line 0,0 0,256 texture BROWN1 offset 8,-4 special 97 away block
thing player1 64,64 90
thing shotgun 200,-0
";

fn refusal(text: &str) -> String {
    Source::parse(text)
        .expect_err("the text is taken")
        .to_string()
}

/// The room with one of its lines in another way.
fn changed(from: &str, to: &str) -> String {
    assert_eq!(ROOM.matches(from).count(), 1, "{from}");
    refusal(&ROOM.replace(from, to))
}

#[test]
fn a_room_is_read() {
    let source = Source::parse(ROOM).unwrap();
    assert_eq!(source.name, "E1M2");
    let room = &source.sectors[0];
    assert_eq!((room.line, room.name.as_str()), (3, "room"));
    assert_eq!(room.floor, (-8, "FLOOR4_8".to_string()));
    assert_eq!(room.ceiling, (120, "CEIL3_5".to_string()));
    assert_eq!((room.light, room.special), (160, 0));
    // What is over a lower ceiling looks as the walls do unless it is
    // said.
    assert_eq!((&*room.step, &*room.top), ("STEP1", "STARTAN3"));
    assert_eq!(room.areas.len(), 2);
    assert!(!room.areas[0].hole && room.areas[1].hole);
    assert_eq!(room.areas[0].points[2], Point { x: 256, y: 256 });
}

#[test]
fn what_is_said_of_a_line_is_read() {
    let source = Source::parse(ROOM).unwrap();
    let line = &source.lines[0];
    assert_eq!(line.texture.as_deref(), Some("BROWN1"));
    assert_eq!(line.offset, Some(Point { x: 8, y: -4 }));
    assert_eq!(line.special, Some((97, Some("away".to_string()))));
    assert!(line.block);
}

#[test]
fn things_look_east_unless_it_is_said() {
    let source = Source::parse(ROOM).unwrap();
    let things: Vec<_> = source
        .things
        .iter()
        .map(|t| (&*t.name, t.at.x, t.angle))
        .collect();
    assert_eq!(things, [("player1", 64, 90), ("shotgun", 200, 0)]);
}

#[test]
fn a_sector_like_another_has_its_own_areas_and_tag() {
    let text = format!("{ROOM}sector more like room\nfloor 8 FLAT1\narea 0,0 0,-64 64,0\ntag up\n");
    let source = Source::parse(&text).unwrap();
    let more = &source.sectors[1];
    assert_eq!(more.floor, (8, "FLAT1".to_string()));
    assert_eq!(more.ceiling, source.sectors[0].ceiling);
    assert_eq!(more.step, "STEP1");
    assert_eq!(more.areas.len(), 1);
    assert_eq!(more.tag.as_deref(), Some("up"));
}

#[test]
fn a_text_with_the_ends_of_lines_of_windows_is_the_same() {
    let windows = ROOM.replace('\n', "\r\n");
    assert_eq!(Source::parse(&windows), Source::parse(ROOM));
}

#[test]
fn errors_name_the_line() {
    for (from, to, error) in [
        (
            "map e1m2",
            "map hall",
            "line 2: HALL is not a map such as E1M1",
        ),
        ("map e1m2", "", "the text does not say which map it is"),
        ("map e1m2", "map e1m2 e1m3", "line 2: e1m3 is too much here"),
        ("sector room", "", "line 4: floor before the first sector"),
        (
            "sector room",
            "sector a like b",
            "line 3: no sector b before this",
        ),
        ("floor -8 floor4_8", "", "line 3: room has no floor"),
        (
            "floor -8 floor4_8",
            "floor 130 X",
            "line 3: the floor of room is above its ceiling",
        ),
        (
            "floor -8 floor4_8",
            "floor 5000 X",
            "line 4: the height is 5000, and not -4096 to 4096",
        ),
        (
            "floor -8 floor4_8",
            "floor -8",
            "line 4: the flat is missing",
        ),
        (
            "step STEP1",
            "step -",
            "line 7: - is not the name of a picture",
        ),
        ("step STEP1", "stair STEP1", "line 7: what is stair?"),
        (
            "area 0,0 0,256 256,256 256,0",
            "area 0,0 0,256",
            "line 8: an area has three corners or more",
        ),
        (
            "area 0,0 0,256 256,256 256,0",
            "",
            "line 3: room has no area",
        ),
        (
            "special 97 away block",
            "special 97",
            "line 11: the tag, or - for none, is missing",
        ),
        (
            "special 97 away block",
            "glass",
            "line 11: glass can not be said of a line",
        ),
        (
            "special 97 away",
            "special 142 -",
            "line 11: the special is 142, and not 1 to 141",
        ),
        (
            "line 0,0 0,256",
            "line 0,0 0,0",
            "line 11: the line has no length",
        ),
        (
            "64,64 90",
            "64,64 91",
            "line 12: things look in one of eight directions: 0, 45...",
        ),
        (
            "64,64 90",
            "64",
            "line 12: 64 is not a point such as 64,-128, with numbers up to 8192",
        ),
        (
            "64,64 90",
            "9000,0",
            "line 12: 9000,0 is not a point such as 64,-128, with numbers up to 8192",
        ),
    ] {
        assert_eq!(changed(from, to), error, "{to}");
    }
}

#[test]
fn a_sector_has_a_name_of_its_own() {
    let text = format!("{ROOM}sector room\n");
    assert_eq!(refusal(&text), "line 14: there is a sector room already");
}

#[test]
fn a_text_without_sectors_is_refused() {
    assert_eq!(refusal("map E1M1"), "the map has no sectors");
    assert_eq!(refusal(""), "the text does not say which map it is");
}

#[test]
fn there_is_an_end_to_what_a_map_can_have() {
    let many = format!("{ROOM}area{}\n", " 1,1".repeat(4000));
    assert_eq!(refusal(&many), "line 14: more than 4000 corners");
    let many = format!("{ROOM}{}", "thing clip 1,1\n".repeat(999));
    assert_eq!(refusal(&many), "line 1012: more than 1000 things");
}
