#---
# rubocop:disable Style/For
def a
  b
end
# rubocop:enable Style/For

# rubocop:todo Style/For, Style/Not
a
# rubocop:enable Style/Not, Style/For

# rubocop:disable Style/For, Style/Not
a
# rubocop:enable Style/For

# rubocop:disable Style/Not
a
b
# rubocop:enable Style/Not
#---
# rubocop:disable Style/For

a
# rubocop:enable Style/For
# rubocop:disable Style/Not
a

# rubocop:enable Style/Not
# rubocop:disable Style/Send
a
# why
# rubocop:enable Style/Send
#---
a # rubocop:disable Style/For
b
# rubocop:enable Style/For
# rubocop:disable Style/Not
c
#---
# rubocop:push -Style/For -Style/Not -- why
a
# rubocop:pop
# rubocop:push +Style/For
a
# rubocop:pop
# rubocop:push -Style/For +Style/Not
a
# rubocop:pop
# rubocop:push
a
# rubocop:pop
# rubocop:push -Style/For
a
b
# rubocop:pop
# rubocop:push -Style/For
a # rubocop:pop
# rubocop:push -Style/Send
b
#---
# Nested.
# rubocop:push -Style/For
# rubocop:push -Style/Not
a
# rubocop:pop
# rubocop:pop
#---
# An interruption.
# rubocop:disable Style/For
a
b
# rubocop:enable Style/For
c
# rubocop:disable Style/For
d
e
# rubocop:enable Style/For
f
#---
# Not in a disabled region.
# rubocop:enable Style/For
c
# rubocop:disable Style/For
d
e
#---
# rubocop:disable Style/For, Style/Not
a
b
# rubocop:enable Style/For
c
# rubocop:disable Style/Not
d
# rubocop:enable all
e
# rubocop:disable all
f
#---
# disable this # rubocop:disable Style/For
a
# rubocop:enable Style/For
# rubocop:disable Style
b(<<~X)
  c
X
# rubocop:enable Style
# rubocop:disable Style/Not
a
# rubocop:enable-next Style/Not
b
#---
# rubocop:push -Style/For
# rubocop:push
# rubocop:push
a
# rubocop:pop
# rubocop:pop
# rubocop:pop
#--- {"source":"\ufeff# rubocop:disable Metrics/AbcSize\na\n# rubocop:enable Metrics/AbcSize\n"}
#---
a\
# rubocop:disable Style/For
a
# rubocop:enable Style/For
#---
# rubocop:disable Metrics/AbcSize
\
# rubocop:enable Metrics/AbcSize
#---
# rubocop:disable Metrics/AbcSize
\
a
# rubocop:enable Metrics/AbcSize
#--- {"source":"\u00a0# rubocop:disable Metrics/AbcSize\na\n# rubocop:enable Metrics/AbcSize\n"}
