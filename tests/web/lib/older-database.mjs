// Makes the database of an older version out of a present one, so that the app
// upgrades it for real.

import fs from 'node:fs';
import path from 'node:path';
import { DatabaseSync } from 'node:sqlite';

const STEPS = path.resolve(import.meta.dirname, '../../../src/store');
const step = (version) => fs.readFileSync(path.join(STEPS, version === 1 ? 'schema.sql' : `schema-${version}.sql`), 'utf8');

/** What the older version did not know is lost. The app must not run. */
export function moveBack(file, version) {
  const older = `${file}.older`;
  const database = new DatabaseSync(older, { enableForeignKeyConstraints: false });
  for (let one = 1; one <= version; one++) database.exec(step(one));
  database.exec(`PRAGMA user_version = ${version}`);
  database.prepare('ATTACH ? AS present').run(file);
  const columns = (schema, table) => database.prepare('SELECT name FROM pragma_table_info(?, ?)').all(table, schema).map(({ name }) => name);
  const tables = database.prepare("SELECT name FROM main.sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%'").all();
  for (const { name } of tables) {
    const present = columns('present', name);
    const shared = columns('main', name).filter((column) => present.includes(column)).map((column) => `"${column}"`).join(', ');
    if (shared) database.exec(`DELETE FROM main."${name}"; INSERT INTO main."${name}" (${shared}) SELECT ${shared} FROM present."${name}"`);
  }
  database.close();
  for (const rest of ['-wal', '-shm']) fs.rmSync(file + rest, { force: true });
  fs.renameSync(older, file);
}
