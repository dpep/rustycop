#--- {"why":"Wide characters count twice in front of an inner call."}
日本語(日本(
  1))
foo("日本語", bar(
  1
))
foo(*bar(
  1))
foo(**bar(
  1))
foo(
    # é
1)
foo(# a
  # b
      1)
super(
1)
foo.(
1)
foo.bar = baz(
1)
a[1] = baz(
1)
a[
1]
a.+(
1)
#--- {"why":"A chain moves as a whole when its start is too far left."}
foo(bar(
         1).baz(2).qux)
     foo(bar(
1
  ).baz)
  foo(bar(
                          1
  ).baz)
foo(x.bar(
                  1
).baz&.qux)
foo(bar(
                  1
).baz + 2)
#--- {"config":{"EnforcedStyle":"special_for_inner_method_call"}}
foo bar(
  1)
foo bar(
      1)
a[1] = bar(
  1)
foo(1, bar(
         1))
#--- {"config":{"EnforcedStyle":"consistent_relative_to_receiver"}}
foo = bar(
  1)
foo.bar.baz(
  1)
"日本".foo(
  1)
foo = bar
  .baz(
  1)
#--- {"config":{"EnforcedStyle":"consistent"}}
foo(bar(
      1))
#--- {"others":{"Layout/ArgumentAlignment":{"Enabled":true,"EnforcedStyle":"with_fixed_indentation"},"Layout/FirstMethodArgumentLineBreak":{"Enabled":true}}}
foo(
    a: 1,
    b: 2)
foo(
    { a: 1,
    b: 2 }, 3)
foo(
    a: 1)
foo(bar(
  1,
  2))
foo(bar.(
  1,
  2))
foo(bar(
  a: 1, b: 2))
foo(bar(
  1))
foo(a.b(
  1)[
  2, 3])
#--- {"others":{"Layout/ArgumentAlignment":{"Enabled":true,"EnforcedStyle":"with_fixed_indentation"},"Layout/FirstMethodArgumentLineBreak":{"Enabled":true},"Layout/HashAlignment":{"Enabled":true,"EnforcedColonStyle":"separator"}}}
foo(
    a: 1,
    b: 2)
#--- {"others":{"Layout/ArgumentAlignment":{"Enabled":true,"EnforcedStyle":"with_fixed_indentation"},"Layout/FirstMethodArgumentLineBreak":{"Enabled":false}}}
foo(
    1)
#--- {"why":"Characters that are wide, or take up no space, or do as vowel signs."}
foo("日本", bar(
  1))
foo("বাংলা", bar(
  1))
foo("தமிழா", bar(
  1))
foo("e\u0301é👍", bar(
  1))
foo("	­", bar(
  1))
#--- {"why":"A call in an argument of a call on something."}
foo(x.bar(baz(
                          1
  )))
#--- {"why":"A chain that starts to the left ends at a call that has it as an argument."}
foo(x.bar(baz(
                          1
).qux))
foo(x.bar(y(
                          1
)).qux(2))
