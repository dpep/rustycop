#--- {"source": "a.object_id == b.object_id\na.object_id != b.c(1).object_id\nobject_id == a.object_id\na.object_id == object_id\na&.object_id == b.object_id\na.object_id(1) == b.object_id\na.object_id === b.object_id\na.object_id.==(é.object_id)\na.object_id&.==(b.object_id)\na.b + c.object_id == (d).object_id\n!a.object_id == b.object_id\n"}
#---
object_id == other.object_id # rubocop:disable Lint/IdentityComparison
object_id == other.object_id
other.object_id == a.object_id # rubocop:disable Lint/IdentityComparison
other.object_id !=
  object_id # rubocop:disable Lint/IdentityComparison
