"""The Bottom Feeders, cut into the page's slots (art/anglerfish/art.toml),
drawn by the original rig (feeder_rig.py: tools/feeders.py and tools/ink.py)
with the traits of feeder_face.py, feeder_kit.py and feeder_lure.py.

    05-gear      carried behind the shoulders
    10-back      the dorsal spines and the neck, by skin
    20-outfit    what it wears on the shoulders
    30-splat     the acid that missed, from Splashed on
    60-head      the head, its sockets, the lure's stalk and the acid on them, by skin
    61-mouth     the jaw's inside: teeth, gums, what it bites
    62-eyes      the eyes and what the face does round them
    64-marks     what the deep or a hook left on the face
    66-lure      what hangs and glows at the stalk's end
    70-headwear  on the crown
    03-murk      the water round it, behind the fish so it never pocks a face

Each trait module has SLOTS: {slot: {option: fn(c, level)}} and LEVELS:
{slot: levels that get a file of their own}; a level with no file of its
own shows the one below it.
"""
import feeder_rig as F

SLOT_NO = {'murk': 3, 'gear': 5, 'back': 10, 'outfit': 20, 'splat': 30, 'head': 60, 'mouth': 61, 'eyes': 62, 'marks': 64, 'lure': 66,
           'headwear': 70}
SEEDS = {'gear': 9, 'outfit': 7, 'mouth': 5, 'eyes': 5, 'marks': 9, 'lure': 13, 'headwear': 11, 'murk': 17}


def modules():
    out = []
    for name in ('feeder_face', 'feeder_kit', 'feeder_lure'):
        try:
            out.append(__import__(name))
        except ModuleNotFoundError as e:
            if e.name != name:
                raise
    return out


def slots():
    """{slot: ({option: fn}, levels)} for every trait slot."""
    out = {
        'outfit': ({'oilskin': lambda c, lv: F.oilskin(c)}, (0,)),
        'mouth': ({'fangs': F.mouth_gnash}, (0,)),
        'eyes': ({'stare': F.eyes_plain}, (0, 3, 4)),
        'lure': ({'bulb': F.lure_bulb}, (0, 2)),
    }  # stand-ins until a trait module draws the slot
    for m in modules():
        for slot, opts in m.SLOTS.items():
            out[slot] = (opts, m.LEVELS.get(slot, (0,)))
    return out


def make(slot, option, level=0, skin=0):
    """One layer as a document: what the page shows for this option at this level."""
    if slot == 'back':
        c = F.rig(21 + skin)
        F.back(c, dict(F.SKINS[skin], i=skin), level)
        return c
    if slot == 'head':
        c = F.rig(21 + skin)
        F.head(c, dict(F.SKINS[skin], i=skin), level)
        return c
    if slot == 'splat':
        return F.splat(option, level)
    opts, levels = slots()[slot]
    fit = getattr(opts[option], 'fit', None)
    c = F.rig(SEEDS.get(slot, 7), fit)
    opts[option](c, level)
    return c


def name(slot):
    return '%02d-%s' % (SLOT_NO[slot], slot)


def layers():
    for k in range(len(F.SKINS)):
        for lv in (0, 2, 3, 4):
            yield name('back'), str(k) + ('@%d' % lv if lv else ''), make('back', None, lv, k)
        for lv in range(5):
            yield name('head'), str(k) + ('@%d' % lv if lv else ''), make('head', None, lv, k)
    for opt in F.SPLATS:
        for lv in range(1, 5):
            yield name('splat'), '%s@%d' % (opt, lv), make('splat', opt, lv)
    for slot, (opts, levels) in slots().items():
        for opt in opts:
            for lv in levels:
                yield name(slot), opt + ('@%d' % lv if lv else ''), make(slot, opt, lv)
