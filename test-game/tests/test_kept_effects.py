"""The sound effects a map leaves in ARAM for the next: runtime/kept_effects.s.

A teleport's effects wait past the fade and go up in the idle end of the
game's ticks, and one asked for before its turn stops the picture while it
goes up. A map that is come back to has them still there, unless something
took their room: going out of a room and back uploads nothing. The case is
A Blurred Line's race, whose crash goes to another map and back and played
its explosion late, with the picture still for twenty frames.

With MSU-1 each package has its own version of an effect, by the rate its
room allows, and the length tells one from another.
"""

import json
import os

import audio
from msu_card import card, far
from play import boot
from test_msu_effects import (AUDIBLE, QUALITY, _likeness_to_the_wav,
                              _the_effect)

YARD = 29
# The kiosk, away from what it has.
SPEAKER = (55, 10, 10)


def _word(sess, name, k):
    raw = far(sess, name, 2 * k + 2)
    return raw[2 * k] | raw[2 * k + 1] << 8


def _wants(sess, entry):
    return far(sess, "FAR_WANTS", entry + 1)[entry]


def _went_up(sess, map_, x, y):
    """Goes to `map_` as a door does, and which effects went up for it or
    were left waiting."""
    waited = set()
    first, n = sess.symbol("SE_FIRST"), sess.symbol("SE_PLACES")
    sess.go_to_map(map_, x, y, ticks=1)
    for _ in range(1200):
        wants = far(sess, "FAR_WANTS", first + n)
        noted = far(sess, "FAR_EFFECT_IN", n)
        waited |= {noted[k] for k in range(n) if wants[first + k] == 3}
        if sess.map_() == map_ and not sess.byte("fade") and \
                not sess.byte("PKG_PENDING"):
            return waited
        sess.run(1)
    raise AssertionError("map %d's package never settled" % map_)


def _taken(sess):
    """What is in ARAM or has a place in it, `(from, to, what)`: the
    package's samples and the effects kept."""
    rom = audio._rom(sess)
    table = audio.in_the_rom(sess.symbol("sample_table"))
    first, n = sess.symbol("SE_FIRST"), sess.symbol("SE_PLACES")
    taken = []
    for k in range(first + n):
        where = _word(sess, "FAR_ARAM_OF", k)
        kept = _word(sess, "SE_KEPT", k - first) if k >= first else 0
        assert not (where and kept), (
            "effect place %d is there and kept at once" % (k - first))
        if k >= first:
            length = _word(sess, "SE_LENGTH", k - first)
        else:
            at = table + 7 * k + 3
            length = rom[at] | rom[at + 1] << 8
        if where or kept:
            taken.append((where or kept, (where or kept) + length, k))
    return sorted(taken)


def _overlaps(sess):
    taken = _taken(sess)
    return [(a, b) for a, b in zip(taken, taken[1:]) if a[1] > b[0]]


def test_out_of_a_map_and_back_uploads_no_effect(tmp_path, core):
    """The kiosk, the yard and the kiosk, with MSU-1, where both packages fit
    in the ARAM together: the way back uploads none of the kiosk's effects,
    and the speaker's sounds as its WAV. Until 2026-12-24 every load with
    MSU-1 uploaded them all."""
    sess = boot(core, rom=card(tmp_path / "card"), msu=True)
    first = _went_up(sess, *SPEAKER)
    assert first, "nothing went up for the kiosk: the case measures nothing"
    assert far(sess, "MSU_SE")[0] == 1
    _went_up(sess, YARD, 10, 10)
    again = _went_up(sess, *SPEAKER)
    assert not again, (
        "back in the kiosk, effects %s went up again; the first time they "
        "were %s" % (sorted(again), sorted(first)))
    sess.walk_until_blocked("left")
    samples, rate, _new = _the_effect(sess, press=True)
    assert abs(samples).max() > AUDIBLE
    likeness, _recorded, _of_the_wav = _likeness_to_the_wav(
        QUALITY[0], samples, rate)
    assert likeness > 0.92, (
        "Attack1, kept from the visit before, does not follow its WAV "
        "(%.3f): something was put over it" % likeness)


def test_an_effect_half_up_goes_on_from_there(tmp_path, core):
    """The speaker asked for while its effect is half up: the rest of it goes
    up then, and it sounds as its WAV. The kiosk's all go up in the fade, so
    the uploads are stopped from outside half way through it, which is what a
    map whose ticks have no time to spare does."""
    sess = boot(core, rom=card(tmp_path / "card"), msu=True)
    with open(os.path.join(sess.cartridge.directory, "effects.json")) as f:
        place = json.load(f)["srcn"][QUALITY[0]]
    sess.go_to_map(*SPEAKER, ticks=1)

    def half_up():
        done = sess.word("PKG_OFS")
        return (sess.map_() == SPEAKER[0] and sess.byte("PKG_CUR") == place
                and 2000 < done < 0xFFFF)
    sess.until("the effect half up", half_up, 400)
    sess.put_byte("PKG_PENDING", 0)
    done = sess.word("PKG_OFS")
    sess.until_control()
    sess.walk_until_blocked("left")
    assert sess.word("PKG_OFS") == done and _wants(sess, place) == 3, (
        "the effect went on going up: the case measures nothing")
    samples, rate, _new = _the_effect(sess, press=True)
    assert _wants(sess, place) == 1
    likeness, _recorded, _of_the_wav = _likeness_to_the_wav(
        QUALITY[0], samples, rate)
    assert likeness > 0.92, (
        "Attack1, gone up in two halves, does not follow its WAV (%.3f)"
        % likeness)


def test_what_is_kept_never_takes_a_package_s_room(tmp_path, core):
    """Through maps whose packages fill the ARAM, with MSU-1 and without:
    each one arrives with every effect it asks for, and no two samples, kept
    or not, share a byte."""
    for msu in (False, True):
        how = dict(rom=card(tmp_path / "card"), msu=True) if msu else {}
        sess = boot(core, **how)
        failures = []
        for map_ in (55, 41, 45, 55, 42, 44, 41, 1, 45, 29, 41, 55):
            sess.put_byte("music_off", 1)
            _went_up(sess, map_, 10, 10)
            _songs, effects = audio.package_samples(
                sess, sess.cartridge.maps.index(map_))
            missing = set(effects) - audio.samples_in_aram(sess)
            if missing or _overlaps(sess):
                failures.append((map_, sorted(missing), _overlaps(sess)))
        assert not failures, (
            "MSU-1 %s: (map, effects missing, samples over each other): %s"
            % (msu, failures))
