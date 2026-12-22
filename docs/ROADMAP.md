# Roadmap

> **Tellforge is finished by its first author.** Everything still to do is listed under
> [Open to contributors](#open-to-contributors) at the end, and anyone may take it on
> ([CONTRIBUTING](../CONTRIBUTING.md)). What follows above it is the record of what was built.

What came, in order. Done steps stay listed with their date; details are in
[measurement 23](measurements/2026-12-17-describe.md). The aim: whatever someone describes, the engine builds the closest game it
can, without depending on an AI. An AI may help with free descriptions (the "anlat" page already can,
inside claude.ai), but it only rewrites them for the same rule-based translator, so the translator
decides what is built.

## 1. A sturdier translator (done, 2026-12-17)

- Negatives: "yağmur olmasın", "arabasız", "karakter istemiyorum" turn things off, not on.
- Writing without Turkish letters and small typos: "yagmur", "arabaa", "karakterr".
- Amount words: "çok araba", "az robot", "kısa süre", "kolay", "zor".
- Words it did not understand are shown under the summary, so missing words can be added.

## 2. The closest thing: a table of ideas (done, 2026-12-17)

What is asked for but missing is mapped to the nearest thing the engine has, and the page says so:

- zombies, monsters, police → chasers (since step 3; at first a crowd)
- gold, coins, supplies, keys → gems
- village, forest, coast, desert → the nearest map built in advance
- fog → light rain (the haze thickens); storm → heavy rain
- a race, survival → their own kinds of game since step 3
- what has no stand-in yet (weapons, animals, flying, saving, playing with friends) is listed as
  "not yet"

## 3. New kinds of games (done 2026-12-17)

Rules in `players/common/src/rules.rs`, apart from the character's own code:

- done: chasers (zombies, police, "run"), getting to a place far away, holding out
- done: a red mark over each chaser
- done: chasers, holding out and getting there in recipes (`games/kacis`)
- done: races (checkpoints in order, best time kept in the browser)

## 4. A summary that can be changed

Each line of the summary can be tapped and changed (map, day or night, weather, numbers with a
slider), so a misunderstanding is one tap away from fixed.

## 5. More maps built in advance

Coast, forest, village, city centre, each with tags, so a description picks the closest one.

## Engine gaps (against Unity and Unreal)

- done (2026-12-17): walkers that look different, game controllers, pausing

**Now first, in this order** (asked for on 2026-12-18; these come before everything below,
including what is left of A–I and items 5–8):

J. **Menus**: a start screen and a settings menu in the game itself, so nothing has to be changed
   in the address.
   - done (2026-12-18): a start screen (the game's name, its level, how to move, "▶ Oyna" or "▶
     Kaldığın yerden devam et", "⚙ Ayarlar") and a settings window (walkers, view, shadows,
     weather, day or night, panels, edges) from the start screen, the pause screen and a ⚙
     button; how games look on this device is kept for the next ones. See measurement 82.
   - done (2026-12-19): the language and the sound in the settings (see measurement 117).
K. **Bringing things in**: real picture textures (photos), ready-made 3D models downloaded from
   elsewhere, and one's own sound files; now patterns and sounds are made by the engine.
   - done (2026-12-18): one's own 3D models (.glb) in the editor ("📦 Model ekle"): read in the
     page (parts and their places, colours, and a picture texture taken onto small triangles),
     put on the ground and brought to a sensible size if far off, kept in this browser, then
     placed as a thing or a place. See measurement 83.
   - done (2026-12-18): one's own sound files ("🔊 Ses ekle" in the editor), kept in this browser
     and played by the rules ("çal zil", "play bell", "звук дзвін") through the game's own sound.
     See measurement 84.
   - done (2026-12-18): a model's pictures drawn as real textures, sharp up close, in both
     players (at most 8 pictures a game, 4 a model). See measurement 85.
   - done (2026-12-18): models, their pictures and sounds carried in a game's file
     (.tellforge.json) and put back in when it is opened in another browser. See measurement 86.
     Links (the game in the address) still carry only the plan, so a game with its own models
     or sounds is sent as a file.
L. **A real programming language**: besides the rules ("anahtarı alınca kapı açılsın"), a code
   language that can do anything, as in the big engines.
   - step 1 (done 2026-12-19): the game's own code ("kod"), a language of Tellforge's own in
     Turkish, English or Ukrainian: numbers, text, lists, if, loops, functions, events that are
     rules, the rules' numbers shared, the game's actions; a "💻 Kod" panel in the editor; kept
     in saved games. See measurement 87.
   - step 2 (done 2026-12-19): `sonra 2 { … }` (later), `ekran(…)` (the code's own lines on
     the screen), keys (`tuş("e")`, `olay tuş e { }`), places (`konum`, `konumum`) and things
     moved (`taşı`); saved games keep the lines and where things are. See measurement 88.
   - step 3 (done 2026-12-19): things made by code (`yarat`, up to 64), the character put
     elsewhere (`ışınla`), lists of things (`eşyalar`, `yerler`); a code editor with colours,
     line numbers, indents kept and the wrong line in red. See measurement 89.
   - step 4 (done 2026-12-19): walkers read and sent by code (`yayalar`, `yaya`,
     `en_yakın_yaya`, `yürüt`); a debugger for code: `yaz(…)` writes a log, `dur()` stops the
     game at that line, and the 🐞 panel shows the code's names, the rules' numbers and the
     log. See measurement 90.
   - step 5 (done 2026-12-19): the character's moves made in kımıltı played from code
     (`hareket("selam")`, `hareketler()`). See measurement 91.
   - step 6 (done 2026-12-19): libraries (code saved by name in the browser, `kullan ad` in any
     game, carried inside the game so files and links take it along); the lines run, with the
     values given, followed step by step in the 🐞 panel. See measurement 92.
   - L is done for now: what comes next is L2 (all of kımıltı's motion), then M.
L2. **All of kımıltı's motion in the engine** (asked for on 2026-12-19, after L, before M):
   - **Moving things:** what kımıltı moves that is not a body (`döndür`, `git`, `ölçekle`, paths,
     hinges): a windmill turning, a door swinging, a car or a bird along its path. Today a
     `.kimilti` look is drawn still.
     - step 1 (done 2026-12-19): a look with clips is kept with them (`look-N.rra`) and played
       on its own corners each frame, in both players; the mill's sails turn. People of the
       game keep still. See measurement 93.
     - step 2 (done 2026-12-19): what plays once waits for the code (`oynat("geçit")`,
       `durdur(…)`), and where it is solid follows it: an opened gate lets one through. A new
       place, "geçit" (a wooden gate). See measurement 94.
   - **The character reacts by itself:** `sarsıl` when hit, `öl` when the game is lost, and moves
     that do something in the game (`çömel` hides, `savun` takes less).
     - done (2026-12-19): shaken (`sarsıl`) when caught, falling (`öl`) and staying down when
       the game is lost, crouching (`çömel`, key 6) hides from the chasers, blocking (`savun`,
       key 7) is not caught; for the person and the four characters who stand on two legs.
       See measurement 95.
   - **Horses and wolves:** kımıltı's beasts (`yürü`, `tırıs`, `koş`, `saldır`, `şahlan`, …) in the
     crowd and as characters to play.
     - done (2026-12-19): a horse and a wolf, each a body for the crowd (and wolves to chase) and
       a character to play, with their own moves; told on the "anlat" page in three languages.
       See measurement 96.
   - L2 is done: next is M (physics for everything).
M. **Physics for everything**: any object knocking into others and rolling, and joints (a door on
   hinges, a chain); a ragdoll whose trunk bends too.
   - step 1 (done 2026-12-19): loose things, in every game and with no physics library: balls
     roll, crates slide and tumble; shoved by walking, kicked, thrown by cars and blasts; off
     walls and each other, down slopes; they knock walkers over. "⚽ Top" and "📦 Kasa" in the
     editor. See measurement 97.
   - step 2 (done 2026-12-19): joints: a door on hinges swings open away from whoever walks into
     it and slowly stops; a chain with a weight hangs from a frame, swings when run into and knocks
     balls. "🚪 Menteşeli kapı" and "⛓ Zincir" in the editor. See measurement 98.
   - step 3 (done 2026-12-19): the trunk bends too: a thrown or fallen body folds at the hips
     (its trunk and head swing over its legs, held up only weakly while limp, stopped by the
     ground), a head nods on a stiff neck. People only; horses and dogs stay one piece. See
     measurement 99.
   - step 4 (done 2026-12-19): balls, crates, doors and chains from the code (`top`, `kasa`,
     `menteşe`, `zincir`, `nesneler()`, `it`), from the game's lines (`prop ball @8`) and from
     the "anlat" page ("3 top, birkaç kasa, zincir ve menteşeli kapı"), in three languages; kept
     where they got to in a saved game. See measurement 100.
   - next: whatever M still lacks is left for later; N (effects after the picture) comes next.
N. **Effects after the picture is drawn**: glow (bloom), shade in corners (ambient occlusion),
   motion blur; sharper shadows near the camera.
   - step 1 (done 2026-12-19): glow: lamps at night, fire, blasts, the sun and bright glints
     glow round their edges, in both players; "Parlama: açık/kapalı" in the settings
     (`#...-noglow`). See measurement 101.
   - step 2 (done 2026-12-19): shade in corners (ambient occlusion): where a wall meets the
     ground, between walls, round a crate against a wall and under feet, worked out from the
     picture's depth, in both players; "Köşe gölgesi: açık/kapalı" in the settings
     (`#...-noao`). See measurement 102.
   - step 3 (done 2026-12-19): motion blur: what the camera turns past or goes by is smeared the
     way it moved (the character and what is near stay sharp), in both players; "Hareket
     bulanıklığı: açık/kapalı" in the settings (`#...-noblur`). See measurement 103.
   - step 4 (done 2026-12-19): sharper shadows near the camera: while following the character, a
     second shadow map 30 m across (three times finer) a little ahead of it, blending into the
     wide one towards its edge, in both players. See measurement 104.
   - N is done: next are the leftovers of A–I and of 5–8 (multiplayer waits for a decision on
     the server).

What Unity and Unreal let people do that Tellforge does not yet. **First, in this order** (asked
for on 2026-12-17; these come before everything below):

A. **A full editor**: drag and drop everything; draw your own map and ground (now maps come from
   OpenStreetMap).
   - step 1 (begun 2026-12-17): placed things dragged to move, a thing deleted, people and locked
     places in the editor
   - step 2 (done 2026-12-17): walls and houses built with two taps (houses 1 to 10 floors),
     moved, deleted, blocking the ground in the game
   - step 3 (done 2026-12-17): an empty field with no OpenStreetMap (`field = 400`, "boş alan"
     on the "anlat" page), roads laid with two taps
   - step 4 (done 2026-12-17): keeping what was built: saved in the browser and as a
     `.tellforge.json` file, listed on the "anlat" page to play, edit again, download or delete
   - step 5 (done 2026-12-17): hills (3 to 20 m, kept gentle enough to walk up), the ground
     lifted under them for walkers and the character
   - step 6 (done 2026-12-17): trees (one tap), groves of seven, rocks (three sizes), in the way
     in the game
   - step 7 (done 2026-12-17): ponds and rivers, no one walks into them, a road across a river
     is a bridge
   - step 8 (done 2026-12-18): pits (2 to 8 m), the ground lowered under them; drawn through
     the map's ground with a lid that marks its depth far away
   - step 9 (done 2026-12-18): water that moves and shines, the character wading in and
     swimming (to its waist), pits without the map's shadow
   - step 10 (done 2026-12-18): the body swims (tipped forward in deep water), walkers step out
     of ground taken away (new water, walls, houses)
   - step 11 (done 2026-12-19): ground laid by hand ("🎨 Zemin", two taps): grass, earth, sand,
     paving or a wooden deck, following the ground under it. Paving is drawn as slabs and a deck
     as boards; steps sound of it (boards hollow), laid grass burns and paving does not. See
     measurement 110.
   - step 12 (done 2026-12-19): what is built is turned and sized after it is placed: walls,
     roads, rivers and fences turned 15° at a time and made longer or shorter; benches, stalls,
     crates and doors turned; houses and laid ground turned a quarter and made bigger or
     smaller; hills, ponds and pits wider or narrower; trees and rocks bigger; walls, houses and
     hills taller or lower. "Geri al" undoes each. See measurement 111.
   - step 13 (done 2026-12-19): several pieces chosen at once (an area, two taps), dragged
     together, copied and pasted (also into another game), turned, deleted; groups kept as
     prefabs for every game; Ctrl+C, Ctrl+V, Ctrl+Z, Delete. See measurement 117.
B. **Code of your own**: rules without limits (Unity's C#, Unreal's Blueprint): numbers kept and
   counted, conditions joined, rules that repeat.
   - step 1 (done 2026-12-17): numbers (`puan +1`, `puan >= 10`, `{puan}` on screen), joined
     conditions (`ve`), repeating rules (`her 30`, `her devirdi`), a Kod box in the editor
     checked as the game reads it
   - step 2 (done 2026-12-18): numbers told in plain words on the "anlat" page, in three
     languages ("her robot devirdiğimde 1 puan, 10 puanda kazanayım")
   - step 3 (done 2026-12-18): rules that wait (`bekle 5`; "10 saniye sonra kapı kapansın"),
     things going away in told games
   - step 4 (done 2026-12-18): choices in a talk (`sor … / Evet / Hayır`, the pick kept in
     `cevap`), told in words too
C. **Physics**: cars that skid and roll, things that break and fall apart, bodies that fall limp.
   - done (2026-12-18): a driven car slides in a hard turn (skid marks, tyres squeal), rolls over
     when it slides too hard or trips sideways on something, lands on its wheels or its roof (then
     it no longer drives), flies over a crest and bounces off walls; it leans in turns and tips
     on slopes. See measurement 58.
   - done (2026-12-18): someone hit by a car faster than 6 m/s is thrown: flies tumbling, arms
     and legs flailing, lands, bounces, lies limp and gets up. See measurement 59.
   - done (2026-12-18): street lamps a car runs into fall over and go dark, their glass and heads
     shattering; a hard crash or a roll sheds bits of the car's paint and glass. The bits fly,
     bounce, lie a while and sink away. See measurement 60.
   - done (2026-12-18): a car running into a wall built in the editor faster than 6 m/s breaks
     a hole through it (its bits fly) and goes on; the way through opens for the walkers and the
     character too. Cars no longer pass through walls one cell thick. See measurement 61.
   - done (2026-12-18): a thrown body's arms, legs and head swing limp, each on its own from
     where it joins (gravity, the jolts of the hit and the landing, joints that bend only so far,
     limbs that stay on the ground). See measurement 62. Item C is done.
D. **Animation**: moves that blend into each other, feet set on steps and slopes.
   - done (2026-12-18): walkers ease into standing when they stop and back into their walk when
     they go; their feet stay on sloping ground (the body goes down to the lower foot, the
     other leg bends at the knee). See measurement 63.
   - done (2026-12-18): the character's own feet on slopes too, fitted where it is drawn (its
     moves themselves are untouched). See measurement 64.
   - done (2026-12-18, with Kaan's go-ahead to change `hero.rs`): the character's standing,
     walking and running mixed by speed, in step, and a lean into turns. See measurement 66.
     Item D is done for now.
E. **Smarter enemies**: hiding, planning, fighting together in groups.
   - done (2026-12-18): chasers see only with nothing in between (hide behind a house or a
     wall), call the others near them, go to where the prey was last seen and look round there,
     come at it from different sides and head off one who runs. See measurement 65.
   - done (2026-12-18): chasers hear shots, crashes, engines and running feet and come to look;
     with three or more after it, the farthest run ahead to cut the prey off; one that gives up
     lies in wait where it is. See measurement 67.
   - done (2026-12-18): a "?" over a chaser that comes to look and a "!" over one that sees the
     character. See measurement 68.
   - done (2026-12-18): a shot no longer hits through a house or a wall (measurement 69).
   - next: chasers that take cover behind things (needs things to shoot back with).
F. **Sound**: sound that comes from where its source is, music.
   - already there before this list: sounds placed where they happen (louder near, from their
     side), the sound of the place (wind, a town's hum, rain) and music made on the spot (day,
     night, faster when hunted).
   - done (2026-12-18): the driven car's engine; crashes, breaking and tyres heard from where
     they happen; chasers call out ("hey!" seeing, "hm?" coming to look); sounds behind a wall
     or a house come muffled. See measurement 69.
   - done (2026-12-19): echo: every sound goes through a reverb and an echo set by the place round
     the ears (open field little, a street between houses a clear echo off the walls, under a
     roof a room); walkers near the ears hum, laugh, cough, whistle and call out now and then,
     each in a voice of its own, and cry out when knocked down. See measurement 107.
   - done (2026-12-19): footsteps that sound of what is underfoot: asphalt, stone, grass, bare
     earth, snow lying, wet ground in the rain, wading in water; the room echo while playing too.
     See measurement 108.
   - done (2026-12-19): steps on wooden decks laid in the editor sound hollow (measurement 110).
G. **Effects**: fire, smoke, explosions.
   - done (2026-12-18): a hurt car smokes from its engine; one done for (or on its roof) smokes
     black, catches fire after 4 s and blows up after 12 s (not with the character in it). The
     explosion throws people near it, knocks the character down, scatters metal, is heard 60 m
     off and leaves the car black and smouldering. See measurement 70.
   - done (2026-12-18): "patlat" in the rules (`explode`, `підірвати`; "kapı patlasın" when
     told in words), and a barrel piece in the editor that blows up when shot, run into by a car
     or near another blast, so a row of them goes up one after another; a blast near a car sets
     it on fire. See measurement 71.
   - done (2026-12-19): fire that spreads: a blast sets the grass (green or dried) round it on
     fire; it creeps from patch to patch, burns out and leaves burnt ground; benches, stalls and
     fences built in the editor catch, burn and are gone (kept in a save); built houses catch
     and burn; rain slows it and a downpour puts it out. Chimneys on the map's pitched roofs and
     on built houses, smoking a little. See measurement 106.
   - next: burnt ground drawn darker; fire hurting the character and frightening walkers.
H. **Ready-made content**: many more models and bodies to choose from (now 21 things and a few
   bodies).
   - done (2026-12-18): 10 more things to take (lantern, ring, crown, compass, shield, hammer,
     ticket, amulet, medal, trophy) and 10 more places (cave, well, farm, factory, hospital,
     school, mill, palace, graveyard, tent), known in Turkish, English and Ukrainian and in the
     editor; the merchant, wizard, villager, doctor and elder each have a body of their own. See
     measurement 72.
   - done (2026-12-18): four figures — skeleton, knight, pirate, ninja — each both a chasers'
     body and a character to play (with the hero's moves and a weapon of its own), told in three
     languages ("şövalye olarak oynayayım, 4 korsan kovalasın"). See measurement 73.
   - done (2026-12-18): street furniture in the editor — bench, market stall (both can be
     turned), fence (two taps; a car breaks through it as through a wall) and litter bin. See
     measurement 74.
   - later: vehicles to place, animals to ride, furniture told in words ("pazar yeri olsun").
I. **Tools to find faults**: a profiler (where the time goes in a frame) and a debugger.
   - done (2026-12-18): the "Ölçüm" panel splits a frame into nine stages (walkers, character,
     effects, cars, physics, rules, sound, upload, draw calls), catches the slowest frame of each
     second and what made it slow, counts stutters, counts what is in the game, draws the last
     240 frames as a graph and copies a report to send. See measurement 75.
   - done (2026-12-18): a debugger ("🐞 Hata ayıkla", or "#debug" in the address): stop the
     game and go on one frame at a time ("." or a button), see what the game sees drawn over
     the picture (blocked ground's edges near the character, each chaser's way, who sees the
     character, where a searching chaser last knew it to be, who lies in wait), and read the
     frame, the character's place and each chaser's state. See measurement 76.
   - later: the same look inside for cars and the rules (which rule fired when), and
     recording a few seconds to play back.

Then, as before (the first three bring "make the game you want" closest):

1. **Rules of your own** (done 2026-12-17: in recipes, and told in plain Turkish on the "anlat"
   page; more to come: opening a way, weather and night, a score): "when this happens, do that" blocks: things to take
   and places to reach, named by the game; when one is taken or reached, or after a while, or when
   caught, show or hide things, say something, add lives or time, send chasers, win or lose.
2. **An editor** (2026-12-17): on the "anlat" page, "Haritada kendim yerleştireyim".
   - done: the start and things placed by tapping
   - done: moving and zooming the view (drag, pinch, wheel, buttons)
   - done: chasers and gems placed by tapping, "Geri al"
   - done: rules chosen from lists, shown in plain Turkish
   - done: an editor game kept in the browser ("Kaydettiklerim") or as a file, and opened again
3. **Any model** (begun 2026-12-17):
   - done: things and places drawn as Sculta-TR, kımıltı or .glb models; 21 made for the words the
     translator knows; characters from a .glb with its own moves
   - done: walls of places stop the character and the walkers (a tower, a door); a deck or a
     bridge stays walkable
   - done: told chasers dressed by what they are (zombi green, polis blue, asker olive, hayalet
     pale, haydut red), in descriptions and recipes (`chaser_look`)
   - done: choosing a model in the editor ("+ Eşya" and "+ Yer" open the list of 21 models)
   - done: chasers with a body of their own: zombi (arms out in front), polis (cap, badge), asker
     (helmet, pack), hayalet (a sheet), haydut (bandana); `[bodies]` in a recipe
   - done: driving: get into any car (E or "🚗 Bin"), drive it anywhere walkable, run people
     down, get out beside it
   - done: a pistol: "ateş" shoots the nearest one ahead (28 m), with a streak and a bang
   - done: animals: dogs and cats walk about among the people (they catch no one and are never
     struck)
   - done: flying: a helicopter parked near the start; it takes off, flies over the roofs and
     lands on open ground
   - done: playing as someone else: a rabbit, a dog, a cat (`[characters]`, "tavşan olarak
     oynayayım", the editor's "Karakter" button)
   - next: a car or helicopter of a game's own model; weapons picked up as things; a dog that
     follows the character
- Languages (done 2026-12-17): pages, telling a game, recipes, the factory and the package in
  Turkish, English and Ukrainian.
4. **On-screen interface** (begun 2026-12-17):
   - done: a task list made from the rules, a bag of things taken, dialogue lines with the
     speaker's name, read in turn; quoted lines in a told game become dialogue
   - done: places that need a thing from the bag (a locked door), people to talk to by walking
     up to them, in recipes and told games
   - next: menus (a start screen, settings), giving a thing to someone, answers to choose in a
     talk
5. **Saving and levels**: saving a game to go on later, settings kept, several levels one after
   another.
   - done (2026-12-18): "💾 Oyunu kaydet" on the pause screen keeps where the game stands in this
     browser; opened again, "▶ Kaldığın yerden devam et" goes on from there (the character's
     place, time, lives, gems, things taken and shown, the bag, the game's numbers, rules that
     have happened, how many chasers). A game that is over is forgotten; a save that no longer
     fits the game is refused. The page's settings were already kept in its address. See
     measurement 77.
   - done (2026-12-18): levels one after another. Told in one text ("1. bölüm: … 2. bölüm: …",
     "Level 1: …", "Рівень 1: …", "ikinci bölümde …"; what comes first is said of every level),
     or chosen from "Kaydettiklerim" in the order ticked. Each level shows "Bölüm 2/3"; won, it
     offers "▶ Sonraki bölüm", and after the last "Bütün bölümler bitti". Levels may be on
     different maps. See measurement 78.
   - done (2026-12-19): walls broken through and barrels blown up in play are kept in a save
     and broken again, quietly, on loading; a level's own numbers (a score) go on into the next
     level of a series. See measurement 105.
6. **Looks**: textures, better light and shadow.
   - done (2026-12-18): materials drawn without picture files. The map carries what each part is
     made of (`.rrm` version 2); both players draw a pattern of its own on each: bricks on built
     walls and stone fronts, tiles on pitched roofs and gravel on flat ones, asphalt with grain,
     patches and thin cracks, grass grain, stains on plaster, clumps in leaves, streaks on bark,
     the sky and the sun in glass. Patterns fade where a pixel is too big for them, so nothing
     shimmers. `#plain` in the address turns them off. See measurement 79.
   - done (2026-12-18): light bouncing off the sunlit ground onto what faces sideways or down, a
     little more and bluer sky light in the shade, a soft sheen of the sun on everything, and wet
     streets in the rain (darker ground and roads, puddles with the sky and the sun in them). See
     measurement 80.
   - done (2026-12-18): white dashed lines down the middle of roads wide enough for two lanes,
     found from the road cells alone; snow lying on what faces up when it snows (thinner on
     roads). See measurement 81.
   - done (2026-12-19): sharper shadows near the camera (see N, step 4).
   - done (2026-12-19): solid lines along both edges of wide roads, and zebra crossings a little
     before each junction. See measurement 109.
7. **Playing together**: several players in one game. Left to contributors (2026-12-19, Kaan's
   choice); see [CONTRIBUTING](../CONTRIBUTING.md).
8. **Out of the browser**: games packed for phones (App Store, Google Play) and computers (Steam).
   - step 1 (done 2026-12-19): a Windows package to hand to someone (not a store release):
     `Tellforge.exe` opens the "tell a game" page and its four maps with a double-click (it
     serves them to that computer only and opens the browser), and the factory comes with its
     three tools for Windows (Fl0wers for maps, kımıltı for motion, Sculta-TR for things) and
     the example recipes, built with `oyun-derle.bat`. `scripts/package-windows.sh`; see
     measurement 112.
   - step 2 (done 2026-12-19): a game told in a real place ("Messina'da gece 5 taş topla"):
     Tellforge.exe has Fl0wers fetch the map and the factory build the game, then the page opens
     it. Maps with their own road paint get no lines from the players. See measurement 113.
   - step 3 (done 2026-12-19): a character told in words ("kırmızı şapkalı dev bir şövalye
     olarak oyna"; `[oyuncu] gorunus` in recipes) is made anew by kımıltı from one of the
     game's characters: size, width, colours, and things on it. See measurement 114.
   - step 4 (done 2026-12-19): beings by name with no AI model (a table of 95, written once:
     dinosaur, dragon, elephant, penguin, robot, king...), made by a generator kımıltı moves;
     characters told in Turkish, English and Ukrainian. See measurement 115.
   - step 5 (done 2026-12-19): rules told in words in three languages: being put at a place,
     night and day, rain, snow and a clear sky, running faster or slower, numbers of the game's
     own ("10 altın kazan"), lives, chasers, being caught, and rules on the game's clock ("3
     saniye sonra …"). See measurement 116.

## Where it stands (2026-12-19)

Kaan called this the last version he builds himself; what is left goes to contributors. Against
Unity and Unreal, every gap on the lists above has a working first version: an editor (building,
shaping, selecting, copying, prefabs), code of one's own and rules told in words, physics, blended
animation, enemies that see and hear, placed sound and music, fire and explosions, menus and
settings, one's own models, pictures and sounds, saving and levels, a profiler and a debugger, and
games that run in any browser (installable as an app) and a Windows package. The one big gap left
is playing together. [CONTRIBUTING](../CONTRIBUTING.md) lists what is open.

- Licence (2026-12-19): Apache License 2.0; every game carries Tellforge's NOTICE and shows
  "Tellforge ile yapıldı". See measurement 118.

- Name (2026-12-19): Rustreal is now Tellforge, before going public. See measurement 119.

- Smooth (2026-12-22): frames of the editor and the game no longer stutter, the editor's tools are in
  tabs. See measurement 120.

- Models (2026-12-22): people with faces, hands and shoes, rounder animals, real cars, cut gems.
  See measurement 121.

- Smooth on weak graphics cards (2026-12-22): the picture fits the machine by itself. See
  measurement 122.

- Rules about gems (2026-12-22): "when I collect 2 gems it snows". See measurement 123.

- Drift games and neon nights (2026-12-22): "Drift game with neon lights at Shibuya Crossing, Tokyo at
  night, in the rain". See measurement 124.

## Open to contributors

**Every step from here on is open to contributors.** Tellforge's first author has finished his
part; these are the next steps, roughly from largest to smallest. Pick one, say so in an issue,
and see [CONTRIBUTING](../CONTRIBUTING.md) for how the work is done here (a measurement note for
each step, three languages, both players).

1. **Playing together**: several players in one game (Unity's Netcode, Unreal's replication).
   A small relay server, or WebRTC with a signalling server, passing each player's position,
   actions and what the rules changed. `players/common/src/script.rs` keeps a game's state in one
   place, so one player can be the authority and the others mirror it.
2. **Packages**: macOS and Linux like the Windows one (`scripts/package-windows.sh`); phone
   stores; Steam.
3. **Editor**: characters, gems and chasers in a selection; prefabs that carry rules; a live
   recipe editor.
4. **Content**: vehicles to place, animals to ride, furniture told in words ("pazar yeri
   olsun"), a car or helicopter of a game's own model, weapons picked up as things.
5. **Enemies**: chasers taking cover behind things.
6. **Effects**: burnt ground drawn darker; fire hurting the character and frightening walkers;
   fog as fog, not light rain; wind and storms.
7. **Rules**: making new things in the middle of a game; giving a thing to someone; which rule
   fired when, shown in the debugger.
8. **Beings and motion**: fish that swim, snakes that slither, birds that fly; kımıltı sit, stand
   and fall clips.
9. **Words**: more ways of saying each thing, a fourth language, Ukrainian adjectives agreeing in
   summaries.
10. **Drifting**: turning wheels, tuning the car in words, people who jump out of the way, other
    drivers to beat; the neon signs and headlights in the wgpu player too.
11. **Players**: pick one of the two (WebGL2 or wgpu) after measuring on phones, and settle the
    defaults (shadows, smooth edges).
