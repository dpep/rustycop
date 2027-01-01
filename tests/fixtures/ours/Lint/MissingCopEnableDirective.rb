#---
# rubocop:disable Style/For, Style/Not
a
# rubocop:enable Style/For
#---
# rubocop:disable Style
a
#---
# rubocop:disable Xyzzy/Foo
# rubocop:disable Style/Xyzzy
# rubocop:disable For
a
#---
# rubocop:push -Style/For
a
#---
# rubocop:push -Style/For
a
# rubocop:pop
b # rubocop:disable Style/For
#---
# rubocop:disable-next Style/For
a
# rubocop:next -Style/Not
b
#---
# Switched off by config as well.
# rubocop:disable Style/Send
a
#---
# rubocop:disable all
a
#---
# Interrupted for a statement, it goes on below.
# rubocop:disable Style/For
# rubocop:enable-next Style/For
a
b
#--- {"config": {"MaxRangeSize": 1}}
# rubocop:disable Style/For
a
# rubocop:enable Style/For
# rubocop:disable Style/Not
a
b
# rubocop:enable Style/Not
# rubocop:disable Style
a
b
# rubocop:enable Style
c # rubocop:disable Style/For
#--- {"config": {"MaxRangeSize": 0}}
# rubocop:disable Style/For
# rubocop:enable Style/For
# rubocop:disable Style/Not
a
# rubocop:enable Style/Not
#--- {"config": {"MaxRangeSize": 1.5}}
# rubocop:disable Style/Send
a
b
c
# rubocop:enable Style/Send
# rubocop:push -Style/For
a
b
c
# rubocop:pop
#--- {"config": {"MaxRangeSize": 2}}
# rubocop:disable Style/For
# rubocop:enable-next Style/For
a
b
c
d
