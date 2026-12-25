-- A database of schema 13, made of the one of schema 12 by the code just before
-- schema 14, with invented data: also a user `jan` with a meal of a photo and
-- one over the daily limit, whose large photo is gone, and a blocked `petr`. As
-- a dump. Never change it: it stands for the databases that are in use.
--
-- All of them have the password "zkusebni heslo".
PRAGMA foreign_keys=OFF;
BEGIN TRANSACTION;
CREATE TABLE user (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    revision INTEGER NOT NULL DEFAULT 1,
    name TEXT NOT NULL,
    -- The name in lower case.
    name_key TEXT NOT NULL UNIQUE,
    password TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN ('admin', 'user')),
    blocked INTEGER NOT NULL DEFAULT 0 CHECK (blocked IN (0, 1)),
    created INTEGER NOT NULL
) STRICT;
INSERT INTO user VALUES(1,1,'eva','eva','$argon2id$v=19$m=19456,t=2,p=1$8qrNMwLyObrUY78KONZfwg$W0DH428e5ZmxXJfhp64FkhC3B8XEatHVx2823qvgCNc','admin',0,1798155898);
INSERT INTO user VALUES(2,3,'jan','jan','$argon2id$v=19$m=19456,t=2,p=1$8qrNMwLyObrUY78KONZfwg$W0DH428e5ZmxXJfhp64FkhC3B8XEatHVx2823qvgCNc','user',0,1798242298);
INSERT INTO user VALUES(3,2,'petr','petr','$argon2id$v=19$m=19456,t=2,p=1$8qrNMwLyObrUY78KONZfwg$W0DH428e5ZmxXJfhp64FkhC3B8XEatHVx2823qvgCNc','user',1,1798245898);
CREATE TABLE session (
    digest TEXT PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    expires INTEGER NOT NULL
, by_google INTEGER NOT NULL DEFAULT 0) STRICT, WITHOUT ROWID;
CREATE TABLE device (
    digest TEXT PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    expires INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
CREATE TABLE profile (
    user_id INTEGER PRIMARY KEY REFERENCES user (id) ON DELETE CASCADE,
    revision INTEGER NOT NULL,
    data TEXT NOT NULL
) STRICT;
INSERT INTO profile VALUES(1,1,'{"height_cm":171.0,"birth_year":1980,"sex":"female","activity":null,"goal":null,"pace":0.25,"target_weight_kg":null,"adjustment_kcal":0.0,"manual":{"kcal":null,"protein":null,"carbs":null,"fat":null,"fiber":null},"hand_cm":null,"diet":{"enabled":true,"limits":{"meal":15.0,"day":50.0}}}');
CREATE TABLE weight (
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    date TEXT NOT NULL,
    kg REAL NOT NULL,
    PRIMARY KEY (user_id, date)
) STRICT, WITHOUT ROWID;
INSERT INTO weight VALUES(1,'2026-05-01',70.4);
CREATE TABLE food (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    revision INTEGER NOT NULL DEFAULT 1,
    name TEXT NOT NULL,
    name_key TEXT NOT NULL,
    kcal REAL NOT NULL,
    protein REAL NOT NULL,
    carbs REAL NOT NULL,
    fat REAL NOT NULL,
    fat_high REAL NOT NULL,
    fiber REAL NOT NULL,
    -- JSON: list of flags for the diet, null when nobody knows.
    flags TEXT NOT NULL, unit TEXT NOT NULL DEFAULT 'g' CHECK (unit IN ('g', 'ml')), saturated_fat REAL, sugars REAL, salt REAL,
    UNIQUE (user_id, name_key)
) STRICT;
INSERT INTO food VALUES(1,1,1,'Ovesné sušenky','ovesné sušenky',452.0,7.5,62.0,18.0,18.0,6.0,'null','g',NULL,NULL,NULL);
INSERT INTO food VALUES(2,1,1,'Tvaroh domácí','tvaroh domácí',113.0,12.4,3.9,5.2,5.2,0.0,'[]','g',2.9,3.5,0.1);
INSERT INTO food VALUES(3,1,1,'Šunka od kosti','šunka od kosti',110.0,19.0,1.0,3.2,3.2,0.0,'[]','g',NULL,NULL,NULL);
CREATE TABLE analysis (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    state TEXT NOT NULL CHECK (state IN ('pending', 'running', 'done', 'failed')),
    -- Grows whenever an answer on its way stops being wanted.
    attempt INTEGER NOT NULL DEFAULT 1,
    precise INTEGER NOT NULL DEFAULT 0 CHECK (precise IN (0, 1)),
    note TEXT NOT NULL,
    failure TEXT,
    -- JSON: what the model wants to know.
    question TEXT,
    -- The last question the user answered, and the answer.
    asked TEXT,
    answer TEXT,
    queued INTEGER NOT NULL
, correction TEXT, task TEXT NOT NULL DEFAULT 'meal'
    CHECK (task IN ('meal', 'dishes', 'recipe', 'label'))) STRICT;
INSERT INTO analysis VALUES(1,1,'done',2,0,'oběd otazka',NULL,NULL,NULL,NULL,1798155899,'bylo to na másle','meal');
INSERT INTO analysis VALUES(2,1,'done',1,0,'obal',NULL,NULL,NULL,NULL,1798155899,NULL,'meal');
INSERT INTO analysis VALUES(3,1,'done',2,0,'x',NULL,NULL,NULL,NULL,1798155899,NULL,'meal');
INSERT INTO analysis VALUES(4,1,'done',1,0,'x',NULL,NULL,NULL,NULL,1798155899,NULL,'meal');
INSERT INTO analysis VALUES(5,1,'done',1,0,'300 g rýže, 2 lžíce oleje, 100 g kapary pro 4',NULL,NULL,NULL,NULL,1798155899,NULL,'recipe');
INSERT INTO analysis VALUES(6,1,'done',1,0,'listek',NULL,NULL,NULL,NULL,1798155899,NULL,'dishes');
INSERT INTO analysis VALUES(7,2,'done',1,1,'',NULL,NULL,NULL,NULL,1798155899,NULL,'meal');
INSERT INTO analysis VALUES(8,2,'failed',1,0,'','daily_limit',NULL,NULL,NULL,1798155899,NULL,'meal');
CREATE TABLE photo (
    analysis_id INTEGER PRIMARY KEY REFERENCES analysis (id) ON DELETE CASCADE,
    version TEXT NOT NULL,
    created INTEGER NOT NULL,
    small BLOB NOT NULL,
    -- NULL when it was too old to keep.
    large BLOB
) STRICT;
INSERT INTO photo VALUES(1,'5b372510ca43d4dd',1798155899,x'ffd8ffe000104a46494600010100000100010000ffc00011080040004003012200021101031101ffda000c03010002110311003f00121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212ffd9',x'ffd8ffe000104a46494600010100000100010000ffc00011080040004003012200021101031101ffda000c03010002110311003f0012121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212121212ffd9');
INSERT INTO photo VALUES(7,'aa11',1798155899,x'ffd8ffd9',x'ffd8ff00ffd9');
INSERT INTO photo VALUES(8,'bb22',1798155899,x'ffd8ffd9',NULL);
CREATE TABLE entry (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    revision INTEGER NOT NULL DEFAULT 1,
    date TEXT NOT NULL,
    time TEXT NOT NULL,
    meal TEXT NOT NULL,
    title TEXT NOT NULL,
    -- How many times the first estimate the items stand for.
    portion REAL NOT NULL DEFAULT 1,
    -- JSON: like those of a food.
    flags TEXT NOT NULL,
    confidence TEXT,
    -- JSON: a product read from its package, until it is saved or refused.
    label TEXT,
    analysis_id INTEGER UNIQUE REFERENCES analysis (id)
, proposals TEXT, before_correction TEXT, flags_said INTEGER NOT NULL DEFAULT 0 CHECK (flags_said IN (0, 1)), unknown TEXT NOT NULL DEFAULT '[]', added_fat TEXT) STRICT;
INSERT INTO entry VALUES(1,1,2,'2026-05-02','07:30','breakfast','Chléb se sýrem',1.0,'[]',NULL,NULL,NULL,NULL,NULL,1,'[]','{"grams":5.0}');
INSERT INTO entry VALUES(2,1,4,'2026-05-02','12:10','lunch','Zeleninová polévka',1.0,'[]','medium',NULL,1,NULL,'{"title":"Zeleninová polévka","items":[{"name":"polévka","grams":300.0,"kcal":95.0,"protein":3.0,"carbs":13.0,"fat":3.0,"fat_high":5.0,"fiber":2.0}],"flags":[],"flags_said":false,"unknown":[],"added_fat":null,"confidence":"medium","portion":1.0,"proposals":[],"question":{"text":"Je v omáčce smetana?","options":["ano","ne","nevím"]}}',0,'[]',NULL);
INSERT INTO entry VALUES(3,1,3,'2026-05-02','15:00','afternoon_snack','Smažený sýr s hranolky',1.0,'["fried","cream"]','medium',NULL,2,NULL,NULL,0,'[]',NULL);
INSERT INTO entry VALUES(4,1,3,'2026-05-03','12:00','lunch','Kuřecí prsa s rýží',1.0,'[]','medium',NULL,3,NULL,NULL,0,'[]',NULL);
INSERT INTO entry VALUES(5,1,2,'2026-05-04','12:00','lunch','Kuřecí prsa s rýží',1.0,'[]','medium',NULL,4,'[{"position":0,"source":"correction","name":"kuřecí prsa","per_100":{"kcal":173.0,"protein":28.0,"carbs":0.0,"fat":6.7,"fat_high":6.7,"fiber":1.3}}]',NULL,0,'[]',NULL);
INSERT INTO entry VALUES(6,1,1,'2026-05-04','16:00','afternoon_snack','Svačina',1.0,'[]',NULL,NULL,NULL,NULL,NULL,1,'[]',NULL);
INSERT INTO entry VALUES(7,1,1,'2026-05-05','12:30','lunch','Dhál',0.9333,'[]',NULL,NULL,NULL,NULL,NULL,0,'["kari pasta"]',NULL);
INSERT INTO entry VALUES(8,1,1,'2026-05-05','19:00','dinner','Kuřecí prsa s rýží',0.5,'[]',NULL,NULL,NULL,NULL,NULL,0,'[]',NULL);
INSERT INTO entry VALUES(9,1,1,'2026-05-06','07:00','breakfast','Chléb se sýrem',1.0,'[]',NULL,NULL,NULL,NULL,NULL,0,'[]','{"grams":5.0}');
INSERT INTO entry VALUES(10,2,1,'2026-05-04','12:15','lunch','Nudle se zeleninou',1.0,'[]',NULL,NULL,7,NULL,NULL,0,'[]',NULL);
INSERT INTO entry VALUES(11,2,1,'2026-05-05','19:00','dinner','',1.0,'[]',NULL,NULL,8,NULL,NULL,0,'[]',NULL);
CREATE TABLE item (
    entry_id INTEGER NOT NULL REFERENCES entry (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    name TEXT NOT NULL,
    grams REAL NOT NULL,
    kcal REAL NOT NULL,
    protein REAL NOT NULL,
    carbs REAL NOT NULL,
    fat REAL NOT NULL,
    fat_high REAL NOT NULL,
    fiber REAL NOT NULL, unit TEXT NOT NULL DEFAULT 'g' CHECK (unit IN ('g', 'ml')), source TEXT CHECK (source IN ('own_food', 'open_food_facts')), code TEXT, added INTEGER NOT NULL DEFAULT 0 CHECK (added IN (0, 1)), saturated_fat REAL, sugars REAL, salt REAL,
    PRIMARY KEY (entry_id, position)
) STRICT, WITHOUT ROWID;
INSERT INTO item VALUES(1,0,'chléb',80.0,190.0,6.2,38.4,1.1,1.3,4.4,'g',NULL,NULL,0,NULL,NULL,NULL);
INSERT INTO item VALUES(1,1,'sýr',40.0,142.0,10.3,0.4,11.2,12.8,0.0,'g',NULL,NULL,0,NULL,NULL,1.1);
INSERT INTO item VALUES(1,2,'tuk navíc',5.0,45.0,0.0,0.0,5.0,5.0,0.0,'g',NULL,NULL,1,NULL,NULL,NULL);
INSERT INTO item VALUES(2,0,'polévka',300.0,95.0,3.0,13.0,3.0,5.0,2.0,'g',NULL,NULL,0,NULL,NULL,NULL);
INSERT INTO item VALUES(2,1,'máslo',10.0,75.0,0.0,0.0,8.0,8.5,0.0,'g',NULL,NULL,0,NULL,NULL,NULL);
INSERT INTO item VALUES(3,0,'smažený sýr s hranolky',400.0,1010.0,32.0,80.0,62.0,75.0,2.0,'g',NULL,NULL,0,NULL,NULL,NULL);
INSERT INTO item VALUES(4,0,'kuřecí prsa',150.0,260.0,42.0,0.0,10.0,10.0,2.0,'g',NULL,NULL,0,NULL,NULL,NULL);
INSERT INTO item VALUES(4,1,'rýže',180.0,235.0,5.0,50.0,1.0,2.0,2.0,'g',NULL,NULL,0,NULL,NULL,NULL);
INSERT INTO item VALUES(5,0,'kuřecí prsa',150.0,200.0,42.0,0.0,3.0,6.0,2.0,'g',NULL,NULL,0,NULL,NULL,NULL);
INSERT INTO item VALUES(5,1,'rýže',180.0,235.0,5.0,50.0,1.0,2.0,2.0,'g',NULL,NULL,0,NULL,NULL,NULL);
INSERT INTO item VALUES(6,0,'Tvaroh domácí',150.0,170.0,18.6,5.9,7.8,7.8,0.0,'g','own_food',NULL,0,1.2,3.4,0.8);
INSERT INTO item VALUES(6,1,'Bílý jogurt krémový 3 %, Luční',150.0,99.0,6.2,7.8,4.5,4.5,0.0,'g','open_food_facts','8590000000015',0,1.2,3.4,0.8);
INSERT INTO item VALUES(6,2,'Citronová limonáda, Bublina',330.0,125.0,0.0,30.7,0.0,0.0,0.0,'ml','open_food_facts','8590000000039',0,1.2,3.4,0.8);
INSERT INTO item VALUES(6,3,'Šunka od kosti',60.0,66.0,11.4,0.6,1.9,1.9,0.0,'g','own_food','8590000000046',0,1.2,3.4,0.8);
INSERT INTO item VALUES(7,0,'červená čočka',74.7,263.0,17.9,44.8,1.1,1.5,8.2,'g',NULL,NULL,0,NULL,NULL,NULL);
INSERT INTO item VALUES(7,1,'olej',2.8,25.0,0.0,0.0,2.8,2.8,0.0,'g',NULL,NULL,0,NULL,NULL,NULL);
INSERT INTO item VALUES(8,0,'kuřecí prsa',75.0,100.0,21.0,0.0,1.5,3.0,1.0,'g',NULL,NULL,0,NULL,NULL,NULL);
INSERT INTO item VALUES(8,1,'rýže',90.0,118.0,2.5,25.0,0.5,1.0,1.0,'g',NULL,NULL,0,NULL,NULL,NULL);
INSERT INTO item VALUES(9,0,'chléb',80.0,190.0,6.2,38.4,1.1,1.3,4.4,'g',NULL,NULL,0,NULL,NULL,NULL);
INSERT INTO item VALUES(9,1,'sýr',40.0,142.0,10.3,0.4,11.2,12.8,0.0,'g',NULL,NULL,0,NULL,NULL,NULL);
INSERT INTO item VALUES(9,2,'tuk navíc',5.0,45.0,0.0,0.0,5.0,5.0,0.0,'g',NULL,NULL,1,NULL,NULL,NULL);
CREATE TABLE query (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    revision INTEGER NOT NULL DEFAULT 1,
    created INTEGER NOT NULL,
    analysis_id INTEGER NOT NULL UNIQUE REFERENCES analysis (id)
, label TEXT) STRICT;
INSERT INTO "query" VALUES(1,1,2,1798155899,6,NULL);
CREATE TABLE dish (
    query_id INTEGER NOT NULL REFERENCES query (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    title TEXT NOT NULL,
    -- JSON: list of items.
    items TEXT NOT NULL,
    -- JSON: like those of a food.
    flags TEXT NOT NULL,
    tip TEXT,
    typical INTEGER NOT NULL CHECK (typical IN (0, 1)),
    -- The entry it was eaten as.
    entry_id INTEGER REFERENCES entry (id) ON DELETE SET NULL,
    PRIMARY KEY (query_id, position)
) STRICT, WITHOUT ROWID;
INSERT INTO dish VALUES(1,0,'Smažený sýr s hranolky','[{"name":"smažený sýr s hranolky","grams":400.0,"kcal":1010.0,"protein":32.0,"carbs":80.0,"fat":62.0,"fat_high":75.0,"fiber":2.0}]','["fried","cream"]','Vyber raději jídlo, které není smažené.',1,NULL);
INSERT INTO dish VALUES(1,1,'Kuřecí prsa s rýží','[{"name":"kuřecí prsa","grams":150.0,"kcal":200.0,"protein":42.0,"carbs":0.0,"fat":3.0,"fat_high":6.0,"fiber":2.0},{"name":"rýže","grams":180.0,"kcal":235.0,"protein":5.0,"carbs":50.0,"fat":1.0,"fat_high":2.0,"fiber":2.0}]','[]',NULL,1,8);
INSERT INTO dish VALUES(1,2,'Hovězí guláš s knedlíkem','[{"name":"guláš","grams":250.0,"kcal":330.0,"protein":28.0,"carbs":12.0,"fat":18.0,"fat_high":24.0,"fiber":2.0},{"name":"knedlík","grams":150.0,"kcal":330.0,"protein":10.0,"carbs":66.0,"fat":2.0,"fat_high":4.0,"fiber":2.0}]','["fatty_meat","spicy"]','Nech si omáčku dát zvlášť.',1,NULL);
INSERT INTO dish VALUES(1,3,'Zeleninová polévka','[{"name":"polévka","grams":300.0,"kcal":95.0,"protein":3.0,"carbs":13.0,"fat":3.0,"fat_high":5.0,"fiber":2.0}]','[]',NULL,1,NULL);
INSERT INTO dish VALUES(1,4,'Svíčková na smetaně se šesti knedlíky','[{"name":"svíčková na smetaně se šesti knedlíky","grams":550.0,"kcal":890.0,"protein":39.0,"carbs":107.0,"fat":34.0,"fat_high":46.0,"fiber":2.0}]','["cream"]','Nech si dát omáčku zvlášť.',1,NULL);
INSERT INTO dish VALUES(1,5,'Pečený losos s bramborovou kaší','[{"name":"pečený losos s bramborovou kaší","grams":420.0,"kcal":610.0,"protein":29.0,"carbs":67.0,"fat":25.0,"fat_high":33.0,"fiber":2.0}]','[]','Kaši vyměň za vařené brambory.',1,NULL);
INSERT INTO dish VALUES(1,6,'Těstoviny s rajčatovou omáčkou','[{"name":"těstoviny s rajčatovou omáčkou","grams":400.0,"kcal":520.0,"protein":28.0,"carbs":82.0,"fat":9.0,"fat_high":14.0,"fiber":2.0}]','[]','Bez sypaného sýra.',1,NULL);
INSERT INTO dish VALUES(1,7,'Rizoto s houbami','[{"name":"rizoto s houbami","grams":400.0,"kcal":560.0,"protein":28.0,"carbs":83.0,"fat":13.0,"fat_high":21.0,"fiber":2.0}]','["cream"]',NULL,1,NULL);
CREATE TABLE request_key (
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    key TEXT NOT NULL,
    created INTEGER NOT NULL,
    entry_id INTEGER REFERENCES entry (id) ON DELETE SET NULL,
    query_id INTEGER REFERENCES query (id) ON DELETE SET NULL, meal_id INTEGER REFERENCES meal (id) ON DELETE SET NULL, reserved INTEGER NOT NULL DEFAULT 0, trouble_id INTEGER REFERENCES trouble (id) ON DELETE SET NULL, draft_id INTEGER REFERENCES draft (id) ON DELETE SET NULL,
    PRIMARY KEY (user_id, key)
) STRICT, WITHOUT ROWID;
INSERT INTO request_key VALUES(1,'schema12-0001',1798155898,1,NULL,NULL,0,NULL,NULL);
INSERT INTO request_key VALUES(1,'schema12-0002',1798155899,NULL,NULL,NULL,0,1,NULL);
INSERT INTO request_key VALUES(1,'schema12-0003',1798155899,2,NULL,NULL,0,NULL,NULL);
INSERT INTO request_key VALUES(1,'schema12-0004',1798155899,3,NULL,NULL,0,NULL,NULL);
INSERT INTO request_key VALUES(1,'schema12-0005',1798155899,4,NULL,NULL,0,NULL,NULL);
INSERT INTO request_key VALUES(1,'schema12-0006',1798155899,5,NULL,NULL,0,NULL,NULL);
INSERT INTO request_key VALUES(1,'schema12-0007',1798155899,6,NULL,NULL,0,NULL,NULL);
INSERT INTO request_key VALUES(1,'schema12-0008',1798155899,NULL,NULL,1,0,NULL,NULL);
INSERT INTO request_key VALUES(1,'schema12-0009',1798155899,7,NULL,NULL,0,NULL,NULL);
INSERT INTO request_key VALUES(1,'schema12-0010',1798155899,NULL,NULL,2,0,NULL,NULL);
INSERT INTO request_key VALUES(1,'schema12-0011',1798155899,NULL,NULL,NULL,0,NULL,1);
INSERT INTO request_key VALUES(1,'schema12-0012',1798155899,NULL,1,NULL,0,NULL,NULL);
INSERT INTO request_key VALUES(1,'schema12-0013',1798155899,8,NULL,NULL,0,NULL,NULL);
INSERT INTO request_key VALUES(1,'schema12-0014',1798155899,9,NULL,NULL,0,NULL,NULL);
INSERT INTO request_key VALUES(1,'schema12-0015',1798155899,NULL,NULL,NULL,0,2,NULL);
CREATE TABLE usage (
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    day TEXT NOT NULL,
    count INTEGER NOT NULL,
    PRIMARY KEY (user_id, day)
) STRICT, WITHOUT ROWID;
INSERT INTO usage VALUES(1,'2026-12-25',7);
INSERT INTO usage VALUES(2,'2026-12-25',2);
CREATE TABLE meal (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    revision INTEGER NOT NULL DEFAULT 1,
    title TEXT NOT NULL,
    title_key TEXT NOT NULL,
    -- JSON: like those of a food.
    flags TEXT NOT NULL,
    -- JSON: list of items.
    items TEXT NOT NULL, portions INTEGER NOT NULL DEFAULT 1 CHECK (portions >= 1), cooked_grams REAL, unknown TEXT NOT NULL DEFAULT '[]',
    UNIQUE (user_id, title_key)
) STRICT;
INSERT INTO meal VALUES(1,1,1,'Dhál','dhál','[]','[{"name":"červená čočka","grams":400.0,"kcal":1410.0,"protein":96.0,"carbs":240.0,"fat":6.0,"fat_high":8.0,"fiber":44.0},{"name":"olej","grams":15.0,"kcal":133.0,"protein":0.0,"carbs":0.0,"fat":15.0,"fat_high":15.0,"fiber":0.0}]',5,1500.0,'["kari pasta"]');
INSERT INTO meal VALUES(2,1,1,'Chléb se sýrem','chléb se sýrem','[]','[{"name":"chléb","grams":80.0,"kcal":190.0,"protein":6.2,"carbs":38.4,"fat":1.1,"fat_high":1.3,"fiber":4.4},{"name":"sýr","grams":40.0,"kcal":142.0,"protein":10.3,"carbs":0.4,"fat":11.2,"fat_high":12.8,"fiber":0.0},{"name":"tuk navíc","grams":5.0,"kcal":45.0,"protein":0.0,"carbs":0.0,"fat":5.0,"fat_high":5.0,"fiber":0.0}]',1,NULL,'[]');
CREATE TABLE request_copy (
    user_id INTEGER NOT NULL,
    key TEXT NOT NULL,
    entry_id INTEGER NOT NULL REFERENCES entry (id) ON DELETE CASCADE,
    PRIMARY KEY (user_id, key, entry_id),
    FOREIGN KEY (user_id, key) REFERENCES request_key (user_id, key) ON DELETE CASCADE
) STRICT, WITHOUT ROWID;
CREATE TABLE trouble (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    revision INTEGER NOT NULL DEFAULT 1,
    -- The meal that caused it, as the user says. Without one it has a time.
    entry_id INTEGER UNIQUE REFERENCES entry (id) ON DELETE CASCADE,
    date TEXT,
    time TEXT,
    strength INTEGER CHECK (strength BETWEEN 1 AND 3),
    -- After the meal.
    hours REAL,
    note TEXT NOT NULL,
    CHECK ((entry_id IS NULL) = (date IS NOT NULL) AND (date IS NULL) = (time IS NULL)),
    CHECK (entry_id IS NOT NULL OR hours IS NULL)
) STRICT;
INSERT INTO trouble VALUES(1,1,1,1,NULL,NULL,1,2.0,'nic moc');
INSERT INTO trouble VALUES(2,1,1,NULL,'2026-05-05','21:00',2,NULL,'');
CREATE TABLE correction (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    -- The name in lower case.
    name_key TEXT NOT NULL,
    -- The same for nearly the same names.
    food_key TEXT NOT NULL,
    -- JSON: values.
    per_100 TEXT NOT NULL,
    UNIQUE (user_id, name_key)
) STRICT;
INSERT INTO correction VALUES(1,1,'kuřecí prsa','kuřecí prsa','kurec prsa','{"kcal":173.0,"protein":28.0,"carbs":0.0,"fat":6.7,"fat_high":6.7,"fiber":1.3}');
CREATE TABLE energy_choice (
    user_id INTEGER PRIMARY KEY REFERENCES user (id) ON DELETE CASCADE,
    -- Until when no other one is made.
    quiet_until TEXT,
    -- Older days were judged already.
    counts_from TEXT
) STRICT;
CREATE TABLE food_code (
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    code TEXT NOT NULL,
    food_id INTEGER NOT NULL REFERENCES food (id) ON DELETE CASCADE,
    PRIMARY KEY (user_id, code)
) STRICT, WITHOUT ROWID;
INSERT INTO food_code VALUES(1,'8590000000046',3);
CREATE TABLE product (
    code TEXT PRIMARY KEY,
    -- When these values came, in seconds since 1970.
    fetched INTEGER NOT NULL,
    -- When newer ones were asked for the last time, also in vain.
    checked INTEGER NOT NULL,
    -- JSON: the product.
    data TEXT NOT NULL
) STRICT, WITHOUT ROWID;
INSERT INTO product VALUES('8590000000015',1798155899,1798155899,'{"name":"Bílý jogurt krémový 3 %","brand":"Luční","quantity":"150 g","unit":"g","per_100":{"kcal":66.0,"protein":4.1,"carbs":5.2,"fat":3.0,"fat_high":3.0,"fiber":null,"saturated_fat":1.9,"sugars":5.2,"salt":0.1},"serving":null,"package":150.0,"doubts":[],"flags":null,"is_name_judged":true,"is_category_known":false,"fat_before":null}');
INSERT INTO product VALUES('8590000000039',1798155899,1798155899,'{"name":"Citronová limonáda","brand":"Bublina","quantity":"500 ml","unit":"ml","per_100":{"kcal":38.0,"protein":0.0,"carbs":9.3,"fat":0.0,"fat_high":0.0,"fiber":null,"saturated_fat":0.0,"sugars":9.3,"salt":0.02},"serving":null,"package":500.0,"doubts":[],"flags":[],"is_name_judged":true,"is_category_known":false,"fat_before":null}');
INSERT INTO product VALUES('8590000000145',1798155899,1798155899,'{"name":"Kakaový krém","brand":"Oříšek","quantity":"350 g","unit":"g","per_100":{"kcal":300.0,"protein":5.0,"carbs":20.0,"fat":null,"fat_high":null,"fiber":null,"saturated_fat":15.0,"sugars":18.0,"salt":0.1},"serving":15.0,"package":350.0,"doubts":["saturated_fat"],"flags":null,"is_name_judged":true,"is_category_known":false,"fat_before":null}');
CREATE TABLE draft (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    revision INTEGER NOT NULL DEFAULT 1,
    -- Seconds since 1970.
    created INTEGER NOT NULL,
    analysis_id INTEGER NOT NULL UNIQUE REFERENCES analysis (id),
    -- JSON; NULL before the first estimate.
    recipe TEXT,
    -- The own meal it was saved as.
    meal_id INTEGER REFERENCES meal (id) ON DELETE SET NULL
) STRICT;
INSERT INTO draft VALUES(1,1,2,1798155899,5,'{"title":"Jídlo z hrnce","items":[{"name":"rýže","grams":300.0,"kcal":1050.0,"protein":21.0,"carbs":234.0,"fat":1.8,"fat_high":2.4,"fiber":0.0},{"name":"oleje","grams":28.0,"kcal":252.0,"protein":0.0,"carbs":0.0,"fat":28.0,"fat_high":28.0,"fiber":0.0}],"flags":null,"unknown":["kapary pro"],"portions":4,"cooked_grams":null,"confidence":"low"}',NULL);
CREATE TABLE shortcut_key (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    -- Of the key only this is stored.
    digest TEXT NOT NULL UNIQUE,
    -- Both in seconds since 1970; NULL before the first request.
    created INTEGER NOT NULL,
    used INTEGER
) STRICT;
CREATE TABLE waist (
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    date TEXT NOT NULL,
    revision INTEGER NOT NULL DEFAULT 1,
    cm REAL NOT NULL,
    PRIMARY KEY (user_id, date)
) STRICT, WITHOUT ROWID;
INSERT INTO waist VALUES(1,'2026-05-01',1,82.5);
CREATE TABLE keeping (
    user_id INTEGER PRIMARY KEY REFERENCES user (id) ON DELETE CASCADE,
    -- The target weight at which keeping it was offered and refused.
    refused_kg REAL,
    -- The weight that is kept and since when; NULL with another goal.
    kg REAL,
    since TEXT,
    -- The weighing at which the user was told that the weight went away.
    told TEXT,
    CHECK ((kg IS NULL) = (since IS NULL) AND (kg IS NOT NULL OR told IS NULL))
) STRICT;
CREATE TABLE second_step (
    user_id INTEGER PRIMARY KEY REFERENCES user (id) ON DELETE CASCADE,
    -- As it is: a code cannot be checked with a digest of it.
    secret BLOB NOT NULL CHECK (length(secret) = 20),
    -- 0 until the first right code; then nobody logs in without one.
    active INTEGER NOT NULL DEFAULT 0 CHECK (active IN (0, 1)),
    -- When the secret was given out, in seconds: it waits only so long for that code.
    started INTEGER NOT NULL,
    -- The last step of time whose code was used. No older one is taken.
    used INTEGER NOT NULL DEFAULT 0,
    -- How many sets of recovery codes were made; only the last one holds.
    recovery_set INTEGER NOT NULL DEFAULT 0,
    -- 1 since somebody said that they have the codes of this set.
    recovery_seen INTEGER NOT NULL DEFAULT 0 CHECK (recovery_seen IN (0, 1))
) STRICT;
CREATE TABLE recovery_code (
    user_id INTEGER NOT NULL REFERENCES second_step (user_id) ON DELETE CASCADE,
    -- Of the code only this is stored.
    digest TEXT NOT NULL,
    PRIMARY KEY (user_id, digest)
) STRICT, WITHOUT ROWID;
CREATE TABLE google (
    user_id INTEGER PRIMARY KEY REFERENCES user (id) ON DELETE CASCADE,
    -- The Google account by which this one is opened, by its id that never
    -- changes. Null for an invitation: who comes first with the verified
    -- address below is the one.
    sub TEXT UNIQUE,
    -- In lower case. Once `sub` is known it is only a label.
    email TEXT NOT NULL UNIQUE,
    created INTEGER NOT NULL
) STRICT;
CREATE TABLE further_photo (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    analysis_id INTEGER NOT NULL REFERENCES analysis (id) ON DELETE CASCADE,
    -- In the order the user gave them; the one in `photo` is the first.
    position INTEGER NOT NULL CHECK (position >= 2),
    -- The rest is as in `photo`.
    version TEXT NOT NULL,
    created INTEGER NOT NULL,
    small BLOB NOT NULL,
    large BLOB,
    UNIQUE (analysis_id, position),
    -- It is found by this.
    UNIQUE (analysis_id, version)
) STRICT;
INSERT INTO further_photo VALUES(1,7,2,'cc33',1798155899,x'ffd8ffd9',x'ffd8ff01ffd9');
PRAGMA writable_schema=ON;
CREATE TABLE IF NOT EXISTS sqlite_sequence(name,seq);
DELETE FROM sqlite_sequence;
INSERT INTO sqlite_sequence VALUES('user',3);
INSERT INTO sqlite_sequence VALUES('entry',11);
INSERT INTO sqlite_sequence VALUES('trouble',2);
INSERT INTO sqlite_sequence VALUES('analysis',8);
INSERT INTO sqlite_sequence VALUES('food',3);
INSERT INTO sqlite_sequence VALUES('correction',1);
INSERT INTO sqlite_sequence VALUES('meal',2);
INSERT INTO sqlite_sequence VALUES('draft',1);
INSERT INTO sqlite_sequence VALUES('query',1);
INSERT INTO sqlite_sequence VALUES('further_photo',1);
CREATE INDEX session_user ON session (user_id);
CREATE INDEX device_user ON device (user_id);
CREATE INDEX analysis_user ON analysis (user_id);
CREATE INDEX analysis_pending ON analysis (queued, id) WHERE state = 'pending';
CREATE INDEX photo_large ON photo (created) WHERE large IS NOT NULL;
CREATE INDEX entry_day ON entry (user_id, date, time, id);
CREATE INDEX query_user ON query (user_id, id);
CREATE INDEX query_created ON query (created);
CREATE INDEX dish_entry ON dish (entry_id) WHERE entry_id IS NOT NULL;
CREATE INDEX request_key_created ON request_key (created);
CREATE INDEX request_key_entry ON request_key (entry_id) WHERE entry_id IS NOT NULL;
CREATE INDEX request_key_query ON request_key (query_id) WHERE query_id IS NOT NULL;
CREATE INDEX request_key_meal ON request_key (meal_id) WHERE meal_id IS NOT NULL;
CREATE INDEX request_key_reserved ON request_key (user_id) WHERE reserved;
CREATE INDEX request_copy_entry ON request_copy (entry_id);
CREATE INDEX trouble_day ON trouble (user_id, date, time, id);
CREATE INDEX request_key_trouble ON request_key (trouble_id) WHERE trouble_id IS NOT NULL;
CREATE INDEX correction_food ON correction (user_id, food_key);
CREATE INDEX food_code_food ON food_code (food_id);
CREATE INDEX item_code ON item (code) WHERE code IS NOT NULL;
CREATE INDEX product_fetched ON product (fetched);
CREATE INDEX draft_user ON draft (user_id, id);
CREATE INDEX draft_created ON draft (created);
CREATE INDEX draft_meal ON draft (meal_id) WHERE meal_id IS NOT NULL;
CREATE INDEX request_key_draft ON request_key (draft_id) WHERE draft_id IS NOT NULL;
CREATE INDEX item_known ON item (name) WHERE source IS NOT NULL;
CREATE INDEX shortcut_key_user ON shortcut_key (user_id);
CREATE INDEX further_photo_large ON further_photo (created) WHERE large IS NOT NULL;
PRAGMA writable_schema=OFF;
COMMIT;
PRAGMA user_version = 13;
