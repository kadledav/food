-- A database of schema 4, made by the code just before schema 5 from the one
-- in schema-3.sql, with an own food that has a barcode, products of Open Food
-- Facts (invented ones), an own meal made of them and an open question, as a
-- dump. Never change it: it stands for the databases that are in use.
--
-- The administrator `sprava` and `eva` have the password "zkusebni heslo".
PRAGMA foreign_keys = OFF;
BEGIN TRANSACTION;
CREATE TABLE analysis (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    task TEXT NOT NULL CHECK (task IN ('meal', 'dishes')),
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
, correction TEXT) STRICT;
INSERT INTO "analysis" VALUES(1,2,'meal','done',1,0,'oběd s otazka',NULL,'{"text":"Je v omáčce smetana?","options":["ano","ne","nevím"]}',NULL,NULL,1798072164,NULL);
INSERT INTO "analysis" VALUES(2,2,'meal','done',1,0,'obal',NULL,NULL,NULL,NULL,1798072164,NULL);
INSERT INTO "analysis" VALUES(3,2,'dishes','done',1,0,'co z menu?',NULL,NULL,NULL,NULL,1798072164,NULL);
INSERT INTO "analysis" VALUES(4,2,'meal','done',3,0,'polévka',NULL,NULL,NULL,NULL,1798098504,'bylo to na másle');
INSERT INTO "analysis" VALUES(5,2,'meal','done',1,0,'polévka otazka',NULL,'{"text":"Je v omáčce smetana?","options":["ano","ne","nevím"]}',NULL,NULL,1798119600,NULL);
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
INSERT INTO "correction" VALUES(1,2,'polévka','polévka','polevk','{"kcal":32.0,"protein":1.0,"carbs":4.3,"fat":2.7,"fat_high":3.3,"fiber":0.7}');
CREATE TABLE device (
    digest TEXT PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    expires INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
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
INSERT INTO "dish" VALUES(1,0,'Smažený sýr s hranolky','[{"name":"smažený sýr s hranolky","grams":400.0,"kcal":1010.0,"protein":32.0,"carbs":80.0,"fat":62.0,"fat_high":75.0,"fiber":2.0}]','["fried","cream"]','Vyber raději jídlo, které není smažené.',1,NULL);
INSERT INTO "dish" VALUES(1,1,'Kuřecí prsa s rýží','[{"name":"kuřecí prsa","grams":150.0,"kcal":200.0,"protein":42.0,"carbs":0.0,"fat":3.0,"fat_high":6.0,"fiber":2.0},{"name":"rýže","grams":180.0,"kcal":235.0,"protein":5.0,"carbs":50.0,"fat":1.0,"fat_high":2.0,"fiber":2.0}]','[]',NULL,1,6);
INSERT INTO "dish" VALUES(1,2,'Hovězí guláš s knedlíkem','[{"name":"guláš","grams":250.0,"kcal":330.0,"protein":28.0,"carbs":12.0,"fat":18.0,"fat_high":24.0,"fiber":2.0},{"name":"knedlík","grams":150.0,"kcal":330.0,"protein":10.0,"carbs":66.0,"fat":2.0,"fat_high":4.0,"fiber":2.0}]','["fatty_meat","spicy"]','Nech si dát jen trochu omáčky.',1,NULL);
INSERT INTO "dish" VALUES(1,3,'Zeleninová polévka','[{"name":"polévka","grams":300.0,"kcal":95.0,"protein":3.0,"carbs":13.0,"fat":3.0,"fat_high":5.0,"fiber":2.0}]','[]',NULL,1,NULL);
CREATE TABLE energy_choice (
    user_id INTEGER PRIMARY KEY REFERENCES user (id) ON DELETE CASCADE,
    -- Until when no other one is made.
    quiet_until TEXT,
    -- Older days were judged already.
    counts_from TEXT
) STRICT;
INSERT INTO "energy_choice" VALUES(2,'2027-01-14',NULL);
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
, proposals TEXT, before_correction TEXT, flags_said INTEGER NOT NULL DEFAULT 0 CHECK (flags_said IN (0, 1))) STRICT;
INSERT INTO "entry" VALUES(1,2,1,'2026-03-01','08:00','breakfast','Tvaroh s rohlíkem',1.5,'null',NULL,NULL,NULL,NULL,NULL,0);
INSERT INTO "entry" VALUES(2,2,1,'2026-03-02','08:00','breakfast','Tvaroh s rohlíkem',1.5,'null',NULL,NULL,NULL,NULL,NULL,0);
INSERT INTO "entry" VALUES(3,2,2,'2026-03-01','12:10','lunch','Kuřecí prsa s rýží',1.0,'[]','medium',NULL,1,NULL,NULL,0);
INSERT INTO "entry" VALUES(4,2,2,'2026-03-02','15:00','afternoon_snack','Smažený sýr s hranolky',1.0,'["fried","cream"]','medium','{"name":"Ovesné sušenky","per_100":{"kcal":452.0,"protein":7.5,"carbs":62.0,"fat":18.0,"fat_high":18.0,"fiber":6.0}}',2,NULL,NULL,0);
INSERT INTO "entry" VALUES(6,2,1,'2026-03-02','19:00','dinner','Kuřecí prsa s rýží',1.0,'[]',NULL,NULL,NULL,NULL,NULL,0);
INSERT INTO "entry" VALUES(7,1,1,'2026-03-01','01:29','late_snack','chléb',1.0,'null',NULL,NULL,NULL,NULL,NULL,0);
INSERT INTO "entry" VALUES(8,2,1,'2026-03-03','08:00','breakfast','Moje snídaně',1.0,'null',NULL,NULL,NULL,NULL,NULL,0);
INSERT INTO "entry" VALUES(9,2,1,'2026-03-04','08:00','breakfast','Tvaroh s rohlíkem',1.5,'null',NULL,NULL,NULL,NULL,NULL,0);
INSERT INTO "entry" VALUES(10,2,1,'2026-03-05','08:00','breakfast','Tvaroh s rohlíkem',1.5,'null',NULL,NULL,NULL,NULL,NULL,0);
INSERT INTO "entry" VALUES(11,2,5,'2026-03-08','12:00','lunch','Zeleninová polévka',1.0,'[]','medium',NULL,4,NULL,'{"title":"Zeleninová polévka","items":[{"name":"polévka","grams":300.0,"kcal":95.0,"protein":3.0,"carbs":13.0,"fat":8.0,"fat_high":10.0,"fiber":2.0}],"flags":[],"confidence":"medium","portion":1.0,"proposals":[],"question":null}',0);
INSERT INTO "entry" VALUES(12,2,1,'2026-03-09','08:00','breakfast','Jogurt a limonáda',1.0,'[]',NULL,NULL,NULL,NULL,NULL,1);
INSERT INTO "entry" VALUES(13,2,1,'2026-03-10','10:00','morning_snack','Svačina z obalu',0.5,'[]',NULL,NULL,NULL,NULL,NULL,0);
INSERT INTO "entry" VALUES(14,2,2,'2026-03-11','12:00','lunch','Hovězí guláš s knedlíkem',1.0,'["fatty_meat","spicy"]','medium',NULL,5,NULL,NULL,0);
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
    flags TEXT NOT NULL, unit TEXT NOT NULL DEFAULT 'g' CHECK (unit IN ('g', 'ml')),
    UNIQUE (user_id, name_key)
) STRICT;
INSERT INTO "food" VALUES(1,2,2,'Tvaroh','tvaroh',130.0,18.0,4.0,4.5,4.5,0.0,'[]','g');
INSERT INTO "food" VALUES(2,2,1,'Müsli','müsli',380.0,10.0,62.0,8.0,9.0,8.0,'null','g');
CREATE TABLE food_code (
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    code TEXT NOT NULL,
    food_id INTEGER NOT NULL REFERENCES food (id) ON DELETE CASCADE,
    PRIMARY KEY (user_id, code)
) STRICT, WITHOUT ROWID;
INSERT INTO "food_code" VALUES(2,'4006381333931',1);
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
    fiber REAL NOT NULL, unit TEXT NOT NULL DEFAULT 'g' CHECK (unit IN ('g', 'ml')), source TEXT CHECK (source IN ('own_food', 'open_food_facts')), code TEXT,
    PRIMARY KEY (entry_id, position)
) STRICT, WITHOUT ROWID;
INSERT INTO "item" VALUES(1,0,'Tvaroh',150.0,195.0,27.0,6.0,6.8,6.8,0.0,'g',NULL,NULL);
INSERT INTO "item" VALUES(1,1,'rohlík',60.0,170.0,5.0,34.0,1.5,2.0,2.0,'g',NULL,NULL);
INSERT INTO "item" VALUES(2,0,'Tvaroh',150.0,195.0,27.0,6.0,6.8,6.8,0.0,'g',NULL,NULL);
INSERT INTO "item" VALUES(2,1,'rohlík',60.0,170.0,5.0,34.0,1.5,2.0,2.0,'g',NULL,NULL);
INSERT INTO "item" VALUES(3,0,'kuřecí prsa',150.0,200.0,42.0,0.0,3.0,6.0,2.0,'g',NULL,NULL);
INSERT INTO "item" VALUES(3,1,'rýže',180.0,235.0,5.0,50.0,1.0,2.0,2.0,'g',NULL,NULL);
INSERT INTO "item" VALUES(4,0,'smažený sýr s hranolky',400.0,1010.0,32.0,80.0,62.0,75.0,2.0,'g',NULL,NULL);
INSERT INTO "item" VALUES(6,0,'kuřecí prsa',150.0,200.0,42.0,0.0,3.0,6.0,2.0,'g',NULL,NULL);
INSERT INTO "item" VALUES(6,1,'rýže',180.0,235.0,5.0,50.0,1.0,2.0,2.0,'g',NULL,NULL);
INSERT INTO "item" VALUES(7,0,'chléb',50.0,120.0,4.0,24.0,1.0,1.0,0.0,'g',NULL,NULL);
INSERT INTO "item" VALUES(8,0,'Tvaroh',150.0,195.0,27.0,6.0,6.8,6.8,0.0,'g',NULL,NULL);
INSERT INTO "item" VALUES(8,1,'rohlík',60.0,170.0,5.0,34.0,1.5,2.0,2.0,'g',NULL,NULL);
INSERT INTO "item" VALUES(9,0,'Tvaroh',150.0,195.0,27.0,6.0,6.8,6.8,0.0,'g',NULL,NULL);
INSERT INTO "item" VALUES(9,1,'rohlík',60.0,170.0,5.0,34.0,1.5,2.0,2.0,'g',NULL,NULL);
INSERT INTO "item" VALUES(10,0,'Tvaroh',150.0,195.0,27.0,6.0,6.8,6.8,0.0,'g',NULL,NULL);
INSERT INTO "item" VALUES(10,1,'rohlík',60.0,170.0,5.0,34.0,1.5,2.0,2.0,'g',NULL,NULL);
INSERT INTO "item" VALUES(11,0,'polévka',300.0,95.0,3.0,13.0,8.0,10.0,2.0,'g',NULL,NULL);
INSERT INTO "item" VALUES(11,1,'máslo',10.0,75.0,0.0,0.0,8.0,8.5,0.0,'g',NULL,NULL);
INSERT INTO "item" VALUES(12,0,'Bílý jogurt 3 %, Luční',150.0,99.0,6.2,7.8,4.5,4.5,0.0,'g','open_food_facts','8590000000015');
INSERT INTO "item" VALUES(12,1,'Citronová limonáda, Bublina',330.0,125.0,0.0,30.7,0.0,0.0,0.0,'ml','open_food_facts','8590000000039');
INSERT INTO "item" VALUES(12,2,'Tvaroh',50.0,65.0,9.0,2.0,2.3,2.3,0.0,'g','own_food','4006381333931');
INSERT INTO "item" VALUES(13,0,'Bílý jogurt 3 %, Luční',75.0,50.0,3.1,3.9,2.3,2.3,0.0,'g','open_food_facts','8590000000015');
INSERT INTO "item" VALUES(13,1,'Citronová limonáda, Bublina',165.0,63.0,0.0,15.4,0.0,0.0,0.0,'ml','open_food_facts','8590000000039');
INSERT INTO "item" VALUES(13,2,'Tvaroh',25.0,33.0,4.5,1.0,1.2,1.2,0.0,'g','own_food','4006381333931');
INSERT INTO "item" VALUES(14,0,'guláš',250.0,330.0,28.0,12.0,18.0,24.0,2.0,'g',NULL,NULL);
INSERT INTO "item" VALUES(14,1,'knedlík',150.0,330.0,10.0,66.0,2.0,4.0,2.0,'g',NULL,NULL);
CREATE TABLE meal (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    revision INTEGER NOT NULL DEFAULT 1,
    title TEXT NOT NULL,
    title_key TEXT NOT NULL,
    -- JSON: like those of a food.
    flags TEXT NOT NULL,
    -- JSON: list of items.
    items TEXT NOT NULL,
    UNIQUE (user_id, title_key)
) STRICT;
INSERT INTO "meal" VALUES(1,2,1,'Moje snídaně','moje snídaně','null','[{"name":"Tvaroh","grams":150.0,"kcal":195.0,"protein":27.0,"carbs":6.0,"fat":6.8,"fat_high":6.8,"fiber":0.0},{"name":"rohlík","grams":60.0,"kcal":170.0,"protein":5.0,"carbs":34.0,"fat":1.5,"fat_high":2.0,"fiber":2.0}]');
INSERT INTO "meal" VALUES(2,2,1,'Svačina z obalu','svačina z obalu','[]','[{"name":"Bílý jogurt 3 %, Luční","grams":150.0,"kcal":99.0,"protein":6.2,"carbs":7.8,"fat":4.5,"fat_high":4.5,"fiber":0.0,"source":"open_food_facts","code":"8590000000015"},{"name":"Citronová limonáda, Bublina","grams":330.0,"kcal":125.0,"protein":0.0,"carbs":30.7,"fat":0.0,"fat_high":0.0,"fiber":0.0,"unit":"ml","source":"open_food_facts","code":"8590000000039"},{"name":"Tvaroh","grams":50.0,"kcal":65.0,"protein":9.0,"carbs":2.0,"fat":2.3,"fat_high":2.3,"fiber":0.0,"source":"own_food","code":"4006381333931"}]');
CREATE TABLE photo (
    analysis_id INTEGER PRIMARY KEY REFERENCES analysis (id) ON DELETE CASCADE,
    version TEXT NOT NULL,
    created INTEGER NOT NULL,
    small BLOB NOT NULL,
    -- NULL when it was too old to keep.
    large BLOB
) STRICT;
INSERT INTO "photo" VALUES(1,'c8002488ca93b7ab',4102444800,X'FFD8FFC0000B080064006401011100FFDA0008010100003F005555555555555555555555555555555555555555FFD9',X'FFD8FFC0000B080064006401011100FFDA0008010100003F005555555555555555555555555555555555555555FFD9');
CREATE TABLE product (
    code TEXT PRIMARY KEY,
    -- When these values came, in seconds since 1970.
    fetched INTEGER NOT NULL,
    -- When newer ones were asked for the last time, also in vain.
    checked INTEGER NOT NULL,
    -- JSON: the product.
    data TEXT NOT NULL
) STRICT, WITHOUT ROWID;
INSERT INTO "product" VALUES('8590000000015',1798119600,1798119600,'{"name":"Bílý jogurt 3 %","brand":"Luční","quantity":"150 g","unit":"g","per_100":{"kcal":66.0,"protein":4.1,"carbs":5.2,"fat":3.0,"fat_high":3.0,"fiber":null,"saturated_fat":1.9,"sugars":5.2,"salt":0.1},"serving":null,"package":150.0,"doubts":[],"fat_before":null}');
INSERT INTO "product" VALUES('8590000000039',1798119600,1798119600,'{"name":"Citronová limonáda","brand":"Bublina","quantity":"500 ml","unit":"ml","per_100":{"kcal":38.0,"protein":0.0,"carbs":9.3,"fat":0.0,"fat_high":0.0,"fiber":null,"saturated_fat":0.0,"sugars":9.3,"salt":0.02},"serving":null,"package":500.0,"doubts":[],"fat_before":null}');
CREATE TABLE profile (
    user_id INTEGER PRIMARY KEY REFERENCES user (id) ON DELETE CASCADE,
    revision INTEGER NOT NULL,
    data TEXT NOT NULL
) STRICT;
INSERT INTO "profile" VALUES(2,2,'{"height_cm":170.0,"birth_year":1990,"sex":"female","activity":"light","goal":"lose","pace":0.5,"target_weight_kg":60.0,"manual":{"kcal":null,"protein":100.0,"carbs":null,"fat":null,"fiber":null},"hand_cm":17.5,"diet":{"enabled":true,"limits":{"meal":15.0,"day":50.0}}}');
CREATE TABLE query (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    revision INTEGER NOT NULL DEFAULT 1,
    created INTEGER NOT NULL,
    analysis_id INTEGER NOT NULL UNIQUE REFERENCES analysis (id)
) STRICT;
INSERT INTO "query" VALUES(1,2,2,4102444800,3);
CREATE TABLE request_copy (
    user_id INTEGER NOT NULL,
    key TEXT NOT NULL,
    entry_id INTEGER NOT NULL REFERENCES entry (id) ON DELETE CASCADE,
    PRIMARY KEY (user_id, key, entry_id),
    FOREIGN KEY (user_id, key) REFERENCES request_key (user_id, key) ON DELETE CASCADE
) STRICT, WITHOUT ROWID;
INSERT INTO "request_copy" VALUES(2,'copies-001',9);
INSERT INTO "request_copy" VALUES(2,'copies-001',10);
CREATE TABLE request_key (
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    key TEXT NOT NULL,
    created INTEGER NOT NULL,
    entry_id INTEGER REFERENCES entry (id) ON DELETE SET NULL,
    query_id INTEGER REFERENCES query (id) ON DELETE SET NULL, meal_id INTEGER REFERENCES meal (id) ON DELETE SET NULL, reserved INTEGER NOT NULL DEFAULT 0, trouble_id INTEGER REFERENCES trouble (id) ON DELETE SET NULL,
    PRIMARY KEY (user_id, key)
) STRICT, WITHOUT ROWID;
INSERT INTO "request_key" VALUES(1,'admin-0001',4102444800,7,NULL,NULL,0,NULL);
INSERT INTO "request_key" VALUES(2,'by-code-v4',4102444800,12,NULL,NULL,0,NULL);
INSERT INTO "request_key" VALUES(2,'by-hand-01',4102444800,1,NULL,NULL,0,NULL);
INSERT INTO "request_key" VALUES(2,'copied-001',4102444800,2,NULL,NULL,0,NULL);
INSERT INTO "request_key" VALUES(2,'copies-001',4102444800,NULL,NULL,NULL,0,NULL);
INSERT INTO "request_key" VALUES(2,'deleted-01',4102444800,NULL,NULL,NULL,0,NULL);
INSERT INTO "request_key" VALUES(2,'eat-meal-1',4102444800,8,NULL,NULL,0,NULL);
INSERT INTO "request_key" VALUES(2,'eat-meal-v4',4102444800,13,NULL,NULL,0,NULL);
INSERT INTO "request_key" VALUES(2,'estimate-v3',4102444800,11,NULL,NULL,0,NULL);
INSERT INTO "request_key" VALUES(2,'label-0001',4102444800,4,NULL,NULL,0,NULL);
INSERT INTO "request_key" VALUES(2,'never-came',4102444800,NULL,NULL,NULL,1,NULL);
INSERT INTO "request_key" VALUES(2,'own-meal-1',4102444800,NULL,NULL,1,0,NULL);
INSERT INTO "request_key" VALUES(2,'own-meal-v4',4102444800,NULL,NULL,2,0,NULL);
INSERT INTO "request_key" VALUES(2,'photo-0001',4102444800,3,NULL,NULL,0,NULL);
INSERT INTO "request_key" VALUES(2,'query-0001',4102444800,NULL,1,NULL,0,NULL);
INSERT INTO "request_key" VALUES(2,'trouble-v3',4102444800,NULL,NULL,NULL,0,1);
INSERT INTO "request_key" VALUES(2,'trouble-v4',4102444800,NULL,NULL,NULL,0,2);
INSERT INTO "request_key" VALUES(2,'waits-v4',4102444800,14,NULL,NULL,0,NULL);
CREATE TABLE session (
    digest TEXT PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    expires INTEGER NOT NULL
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
INSERT INTO "trouble" VALUES(1,2,1,1,NULL,NULL,2,2.0,'tlak');
INSERT INTO "trouble" VALUES(2,2,1,NULL,'2026-03-02','20:00',1,NULL,'večer');
CREATE TABLE usage (
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    day TEXT NOT NULL,
    count INTEGER NOT NULL,
    PRIMARY KEY (user_id, day)
) STRICT, WITHOUT ROWID;
INSERT INTO "usage" VALUES(2,'2026-12-24',6);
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
INSERT INTO "user" VALUES(1,1,'sprava','sprava','$argon2id$v=19$m=19456,t=2,p=1$gFwgv5q4Pn/gop2OYkXgkA$xcogD4UJH8dFR0Sns4YbSGJRuQs0gKKASh0jV2auC+s','admin',0,1798072164);
INSERT INTO "user" VALUES(2,1,'eva','eva','$argon2id$v=19$m=19456,t=2,p=1$KLYZEpa+MyNsDHBJOOOSYw$fj804S9zWSJLe2IdxTFbNQitYZGZR2HinS5dZaNLRLc','user',0,1798072164);
CREATE TABLE weight (
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    date TEXT NOT NULL,
    kg REAL NOT NULL,
    PRIMARY KEY (user_id, date)
) STRICT, WITHOUT ROWID;
INSERT INTO "weight" VALUES(2,'2026-02-01',66.2);
INSERT INTO "weight" VALUES(2,'2026-02-15',65.8);
INSERT INTO "weight" VALUES(2,'2026-03-01',65.0);
INSERT INTO "weight" VALUES(2,'2100-01-01',64.0);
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
DELETE FROM "sqlite_sequence";
INSERT INTO "sqlite_sequence" VALUES('user',2);
INSERT INTO "sqlite_sequence" VALUES('food',2);
INSERT INTO "sqlite_sequence" VALUES('entry',14);
INSERT INTO "sqlite_sequence" VALUES('analysis',5);
INSERT INTO "sqlite_sequence" VALUES('query',1);
INSERT INTO "sqlite_sequence" VALUES('meal',2);
INSERT INTO "sqlite_sequence" VALUES('trouble',2);
INSERT INTO "sqlite_sequence" VALUES('correction',1);
COMMIT;
PRAGMA user_version = 4;
