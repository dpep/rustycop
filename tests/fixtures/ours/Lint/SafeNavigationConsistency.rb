#---
é&.a && é&.b
é.a && é&.b
é.a || é&.b
é&.a || é.b
é&.a && é.b && é&.c
é&.a || é.b && é&.c
é&.a && (é&.b || é.c)
é&.nil? && é&.b
é.nil? || é&.b
é.nil? && é&.b
é&.a && é + 1
é&.a || é + 1
é&.a || é::b
é&.a && ö&.a
a && é&.b && é&.c
(é&.a || b) && é&.c
é.a || b && é&.c && é&.d
é&.a && b || é&.c
b && é&.c || é&.d && é&.e
é.a && b || é&.c
#--- {"config":{"AllowedMethods":["a"]}}
é.a && é&.b
#--- {"why":"Under both operators, and plain ones on either side."}
a&.b && c || a&.d
c || a&.b && a&.d
c || a&.b || d && a&.e
a&.b || c && a.d
a.b && c || a&.d || a&.e
(a&.b || a.c) && a&.d || a.e
a&.b && a.nil? || a&.c
a && a&.b || a.c && a&.d
a&.b || c and a.d and e || a&.f
c && a.b || d and a&.e
c && a.b || d and a&.e and f || a&.g
