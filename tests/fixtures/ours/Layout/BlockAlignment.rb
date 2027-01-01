#--- {"why":"What the end lines up with, after wide characters."}
日本 = foo do
  end
日本.foo do
     end
日本 = foo do |a|
     end
"日本"; foo do
      end
foo(1, bar do
  end)
foo 1, bar { |a|
  }
a, b = foo do
  end
*a = foo do
  end
a ||= foo do
  end
a && foo do
  end
a = b || foo do
    end
foo *bar {
  }
foo << bar do
  end
foo <<
  bar {
}
a[foo {
  }]
a[1, foo {
}]
a[foo {
}] = 1
a.b = foo do
  end
a&.b = foo {
  }
def a = foo do
  end
private def a = foo do
  end
foo&.bar baz {
  }
foo if bar do
  end
#--- {"why":"Chains, over lines."}
foo
  .日本(1)
  .baz do
end
foo
  .bar
  .baz do
    end
foo.bar(
  1
).baz do
  end
foo(
  a[1,
    2]
  ).baz {
}
foo.bar[
  1
  ].baz {
}
foo(1,
    2).baz do |a|
  end
foo {
  1
}.bar {
  }
foo do
  _1
  end
foo do
  it
  end
-> do
  end
foo ->(a) {
  }
a = [foo {
  }]
foo(bar, {
      a: 1
    }) do
  end
super do
  end
yield(foo do
  end)
foo.bar do a
  end
	foo do
		a
		end
#--- {"config":{"EnforcedStyleAlignWith":"start_of_block"}}
foo.日本 do
end
foo.日本 do
       end
foo
  .bar do
end
foo
  .bar do
  end
foo.bar
   .baz { |a|
}
#--- {"config":{"EnforcedStyleAlignWith":"start_of_line"}}
日本 = foo
  .bar do
  end
日本 = foo
  .bar do
end
foo.bar do
  end
#--- {"others":{"Layout/IndentationStyle":{"Enabled":true,"EnforcedStyle":"tabs"}}}
	foo do
	  end
	foo do
end
	日本; foo do
end
  a = foo do
	end
foo 1, bar {
	}
#--- {"why":"What is called on the block, and brackets before the line of the do."}
  a = foo do
      end[1]
  a = foo do
      end&.bar
  a = foo do
      end.bar
foo a[1],
  b do |x|
  end
foo a[1,
  2] do
  end
foo (1 +
  2) do
  end
foo(a[1], [2,
  3]) do
  end
#--- {"why":"Brackets before the line of the do.","config":{"EnforcedStyleAlignWith":"start_of_block"}}
foo a[1],
  b do |x|
  end
foo a[1],
  b do |x|
end
foo a[1,
  2] do
  end
foo a[1,
  2] do
end
foo (1 +
  2) do
  end
foo (1 +
  2) do
end
foo(a[1], [2,
  3]) do
  end
foo(a[1], [2,
  3]) do
end
foo(1,
  2) do
end
