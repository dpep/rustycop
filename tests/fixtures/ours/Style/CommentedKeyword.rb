#---
def a # b
  1
end # c

class A # b
end	# c
module B # :nodoc:
end
begin   # b
  1
end
  def c; end # d
x = begin # b
  1
end
def d() = 1 # e
if a # b
end # :yields: a
defined? a # b
#---
class A < B #[String]
end
class A < ::B::C # [String]
end
class A #[String]
end
class A < B #[]
end
def a #: void
end #: void
def b # : void
end
class C #: void
end
#---
def a # steep:ignore
end # steep:ignore Foo
def b # steep:ignored
end #  steep:ignore
def c # rubocop:disable Style/For
end # rubocop:foo
def d # foo # rubocop : todo Style/For
end
begin; end while a # b
