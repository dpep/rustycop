#--- {"why":"Wide characters, and comments that move."}
日本 do |a| "é" end
日本 { |a|
  "é"
}
foo { # 日本
  1
}
foo { |a| # é
  1
} # b
foo.bar { # é
  1
}.baz
a = foo { # é
  1
}
foo {1
}
foo do|a|1 end
foo {|a|
1}
foo {
  _1 }
foo {
  it
}
-> {
  1
}
foo { # rubocop:disable Lint/Void
  1
}
#--- {"why":"Where only one kind of delimiter will do."}
foo bar do 1 end
foo bar {
  1
}
foo bar, baz {
  1
}
foo(bar {
  1
})
foo a: bar {
  1
}
foo({ a: bar {
  1
} })
foo a && bar {
  1
}
foo(a) { 
  1
}.b do 2 end
a = foo {
  1
}.b
foo bar.baz {
  1
}
foo [bar {
  1
}]
foo.a = bar {
  1
}
foo bar { baz {
  1
} }
yield foo {
  1
}
super foo {
  1
}
foo bar do |a| a end
foo.bar 1 do 2 end
foo[1] do 2 end
foo do
  1
rescue
  2
end
foo do 1 rescue 2 end
foo do 1; rescue; 2 end
foo do 1; ensure; 2 end
foo do 1; rescue A; 2 end
foo do 1; rescue => e; 2 end
foo do 1; rescue; 2; else; 3 end
foo do; rescue; 2 end
until foo { 1 }
end
while (foo do 1 end)
end
while a && (foo do 1 end)
end
for a in foo { 1 } do 2 end
#--- {"config":{"EnforcedStyle":"semantic"}}
日本 = foo do 1 end
日本 { 1 }
foo do |a| "é" end.bar
foo {
  1
}
a = b || foo do 1 end
foo(bar do 1 end)
[foo { 1 }]
(1..foo { 1 })
(1...foo { 1 })
a ||= foo { 1 }
(foo do 1 end)
foo { bar { 1 } }
def a
  foo { 1 }
end
def a
  foo { 1 }
  2
end
a && foo { 1 }
if foo { 1 }
end
foo { 1 } if a
#--- {"config":{"EnforcedStyle":"semantic","AllowBracesOnProceduralOneLiners":true,"FunctionalMethods":["let"],"ProceduralMethods":["tap"]}}
foo { 1 }
foo {
  1
}
let(:a) { 1 }
let(:a) {
  1
}
let(:a) do 1 end
a = b.tap { 1 }
a = b.tap do 1 end
#--- {"config":{"EnforcedStyle":"braces_for_chaining"}}
foo do
  1
end.日本
foo do
  1
end&.日本
foo {
  1
}
foo {
  1
}.bar {
  2
}
foo do 1 end
foo do
  1
end.bar = 2
foo do
  _1
end.a
#--- {"config":{"EnforcedStyle":"always_braces","AllowedMethods":["foo"],"AllowedPatterns":["^日"]}}
foo do 1 end
日本 do 1 end
bar do
  1
end
bar 1 do
  1
end
bar(1) do |a| # é
  1
end
bar 1, baz do
  1
end
#--- {"config":{"EnforcedStyle":"always_braces","BracesRequiredMethods":["foo"]}}
foo do
  1
end
#--- {"config":{"BracesRequiredMethods":["foo"]}}
foo do
  1
end
foo {
  1
}
bar.foo do 1 end
#--- {"why":"Arguments of arguments, and comments after more code."}
foo super(bar {
  1
})
foo yield(bar {
  1
})
foo 1, { a: bar {
  1
} }
foo 1, a: bar {
  1
}
a + bar {
  _1
}
a + bar {
  1
}
a.+ b {
  1
}, 2
foo do 1; rescue; 2; rescue; 3 end
foo {
  1
}.bar { 2 }.baz # é
foo {
  1
}.bar { 2
}.baz # é
foo {
  1
}; x = 1 # é
x = [foo {
  1
}, 2] # é
foo {
  1
}.bar(1, # é
      2)
foo {
  1
}.日本.b # é
#--- {"config":{"EnforcedStyle":"semantic"}}
foo { 1 }
foo { 1 }
for a in foo { 1 } do foo { 1 } end
def a
  foo { 1 }
  bar
  foo { 1 }
end
#--- {"source": "a {\n  b\n} # # rubocop:disable Lint/Void\na {\n  b\n} # c # rubocop:disable Lint/Void\na {\n  b\n} # c\n"}
