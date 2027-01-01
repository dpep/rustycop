#---
foo = foo
@foo = @foo
@@foo = @@foo
$foo = $foo
Foo = Foo
foo = bar
foo = @foo
@foo = foo
@foo = @bar
foo = foo.bar
foo = foo()
foo = (foo)
#---
# Constants and where they are.
A::Foo = A::Foo
A::Foo = B::Foo
A::Foo = Foo
::Foo = ::Foo
::Foo = Foo
Foo = ::Foo
Foo = Bar
Foo = foo
#---
# Several at once.
foo, bar = foo, bar
foo, bar = bar, foo
foo, bar = foo, baz
foo, bar = foo
foo, bar = foo, bar, baz
foo, @bar, @@baz, $qux = foo, @bar, @@baz, $qux
foo, bar = *foo, bar
foo, *bar = foo, bar
foo.a, bar = foo.a, bar
foo, bar = [foo, bar]
#---
# `||=` and `&&=`.
foo ||= foo
foo &&= foo
foo += foo
foo ||= bar
@foo ||= @foo
@foo &&= @bar
$foo ||= $foo
@@foo &&= @@foo
Foo ||= Foo
Foo ||= Bar
A::Foo ||= B::Foo
#---
# `||=` on an attribute or an element.
foo.bar ||= foo.bar
foo.bar ||= foo.baz
foo.bar ||= baz.bar
foo&.bar ||= foo&.bar
foo&.bar ||= foo.bar
foo.bar ||= foo.bar(1)
foo[1] ||= foo[1]
foo[1] ||= foo[2]
foo[1] ||= bar[1]
foo[a.b] ||= foo[a.b]
foo[1, 2] &&= foo[1, 2]
foo[1, 2] &&= foo[1]
foo[1] &&= foo[1, 2]
self.foo ||= self.foo
self.foo ||= foo
#---
# An attribute.
foo.bar = foo.bar
foo.bar = foo.baz
foo.bar = bar.bar
foo.bar = foo.bar(1)
foo.bar = foo.bar + 1
foo&.bar = foo&.bar
foo&.bar = foo.bar
self.foo = self.foo
self.foo = foo
self.foo = other
foo.bar = bar
foo.bar = 1
foo.bar == foo.bar
#---
# An element.
foo = {}
bar = 1
foo[bar] = foo[bar]
foo[bar] = foo[baz]
foo[bar] = qux[bar]
foo[bar] = foo.at(bar)
foo[bar] = foo.fetch(bar)
foo[bar] = bar
foo[bar.baz] = foo[bar.baz]
foo["a"] = foo["a"]
foo[:a] = foo["a"]
foo[1, 2] = foo[1, 2]
foo[1, 2] = foo[1]
foo[1] = foo[1, 2]
foo[1, 2] = foo[1, 3]
foo[] = foo[]
foo[bar, baz.x] = foo[bar, baz.x]
foo[1] = 2
#--- {"config": {"AllowRBSInlineAnnotation": true}}
foo = foo #: Integer
foo = foo # Integer
@foo = @foo #: Integer
Foo = Foo #: Integer
foo, bar = foo, bar #: Integer
foo ||= foo #: Integer
foo.bar = foo.bar #: Integer
foo[1] = foo[1] #: Integer
#--- {"config": {"AllowRBSInlineAnnotation": false}}
foo = foo #: Integer
#--- {"config": {"AllowRBSInlineAnnotation": true}}
# An annotation before it, and one that the file's own comments leave.
#: Integer
foo = foo
bar = 1
#--- {"config": {"AllowRBSInlineAnnotation": true}}
# frozen_string_literal: true
#: Integer
foo = foo
#--- {"config": {"AllowRBSInlineAnnotation": true}}
#: coding: utf-8
foo = foo
#--- {"config": {"AllowRBSInlineAnnotation": true}}
#!/usr/bin/env ruby
#: Integer
foo = foo
#--- {"config": {"AllowRBSInlineAnnotation": true}}
#!/usr/bin/env ruby
# encoding: utf-8
# frozen_string_literal: true
#: Integer
foo = foo
#--- {"config": {"AllowRBSInlineAnnotation": true}}
# Under something whose condition comes first in the tree, or last.
begin
  foo = foo #: Integer
end while bar
begin
  foo = foo #: Integer
end until bar
foo = foo while bar #: Integer
foo = foo until bar #: Integer
foo = foo if bar #: Integer
foo = foo unless bar #: Integer
while bar
  foo = foo #: Integer
end
(
  foo = foo #: Integer
) while bar
(
  foo = foo #: Integer
) until bar
(
  foo = foo #: Integer
) if bar
#--- {"config": {"AllowRBSInlineAnnotation": true}}
# In a heredoc, and below one.
a = <<~X
  #{
    foo = foo #: Integer
  }
X
foo = foo #: Integer
b(<<~X) #: Integer
  c
X
foo = foo
#--- {"config": {"AllowRBSInlineAnnotation": true}}
# On other lines than its last.
foo =
  foo #: Integer
foo = #: Integer
  foo
foo = foo
#: Integer
foo.bar = #: Integer
  foo.bar
foo, bar = foo, #: Integer
  bar
foo, bar = #: Integer
  foo, bar
def a
  #: Integer
  foo = foo
end
[foo = foo, #: Integer
 foo = foo]
#--- {"config": {"AllowRBSInlineAnnotation": true}}
# What reads as an encoding is the file's, wherever it is, if it comes first.
foo = foo #: coding: utf-8
bar = bar #: Integer
#--- {"config": {"AllowRBSInlineAnnotation": true}}
# frozen_string_literal: true
foo = foo #: coding: utf-8
bar = bar #: coding: utf-8
#--- {"config": {"AllowRBSInlineAnnotation": true}}
# -*- frozen_string_literal: true -*-
foo = foo #: coding: utf-8
#--- {"config": {"AllowRBSInlineAnnotation": true}}
#!/usr/bin/env ruby
foo = foo #: coding: utf-8
#--- {"config": {"AllowRBSInlineAnnotation": true}}
<<~X
  #{
    foo = foo #: Integer
  }
X
bar = bar
