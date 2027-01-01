#---
# Almost the keyword.
a # rubcop:disable Style/For
a # robocop: disable Style/For
a # RuboCop:disable Style/For
a # Rubocop : enable Style/For
a # rubocops:todo-next Style/For
a # rubo-cop:push
a # rubocopxyz:disable Style/For
a # cop:disable Style/For
a # ruboc:disable Style/For
a # rubocopss:disable Style/For
a # rabacup:disable Style/For
a # rubcop:disabled Style/For
a # TODO: disable this
## rubocop:disable Style/For
## rubcop:disable Style/For
#---
# Modes.
# rubocop:
# rubocop:disabled Style/For
# rubocop: foo # rubocop:disable Style/For
# rubocop:disable
# rubocop:disable -- why
# rubocop:next
# rubocop:push
# rubocop:pop
# rubocop:push Style/For
# rubocop:push +Style/For -Style/Not
# rubocop:push +Style/For Style/Not
# rubocop:pop Style/For
# rubocop:pop +Style/For
# rubocop:next Style/For
# rubocop:next -Style/For
a
#---
# Names.
# rubocop:disable Style/For Style/Not
# rubocop:disable Style/For, Style/Not -- why
# rubocop:disable Style/For , Style/Not
# rubocop:disable Style/For why
# rubocop:disable Style/Fro
# rubocop:disable Style/Xyzzy
# rubocop:disable Style, Fro
# rubocop:disable For
# rubocop:disable Lint/For
# rubocop:disable all
# rubocop:enable all, Style/For
# rubocop:push +Style/Fro -Style
# rubocop:push +Style -Style/Fro
#---
# Several on one line.
# rubocop:disable Style/For # rubocop:disable Style/Not
# rubocop:disable Style/For # rubocop:todo Style/Not, Style/For
# rubocop:disable Style/For # rubocop:enable Style/Not
# rubocop:disable Style/For # rubocop:disable all
# rubocop:disable Style/For why # rubocop:disable Style/Not
# rubocop:disable Style/For -- why # rubocop:disable Style/Not
# rubocop:disable Style/For -- see # rubocop:disable Style/Not there
# rubocop:push # rubocop:push
# rubocop:disable Style/For # rubocop:disable Style/Not why
#---
a # rubocop:disable-next Style/For
a # rubocop:next -Style/For
a # rubocop:enable-next Style/For
a # rubocop:disable Style/For
# rubocop:todo-next Style/For
a # foo # rubocop:foo
