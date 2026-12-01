select 
notes.note_id as id,
any_value(notes.note_title) as title,
any_value(notes.modified) as modified,
any_value(notes.note_type) as type,
any_value(notes.path) as path,
list(distinct tags.tag) as tags,
list(distinct author_notes.note_title) as authors,
any_value(parents.source_parents) as source_parents,
from notes
left join tags on notes.note_id = tags.note_id
left join (select to_anchor, note_id from refs where kind == 'author') as authors on notes.note_id = authors.note_id
left join notes as author_notes on authors.to_anchor = author_notes.note_id
left join (
  select note_id, list(to_anchor order by line, start_col) as source_parents
  from (select distinct note_id, to_anchor, line, start_col from refs where kind == 'parent')
  group by note_id
) as parents on notes.note_id = parents.note_id
left join refs on notes.note_id = refs.note_id
group by notes.note_id
order by modified desc
