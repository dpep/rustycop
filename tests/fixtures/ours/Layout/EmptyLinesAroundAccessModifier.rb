#---
class É
  private
  a
  protected # é

  b

  # é
  public
end
#--- {"why":"above the first line, RuboCop looks at the last one"}
private
a
#--- {"why":"above the first line, RuboCop looks at the last one"}
private

a = 1
#--- {"source":"private\n\na"}
#--- {"why":"a class that has ended still counts"}
class A
  class B <
    C
    private
    a
  end
  private
  a
end
private
b
#---
class << self
  private

  a
  private
end
module É
  module_function()
  private if a

  public unless a
  a ? private : public
  (protected)
  private; a
  private é
end
#---
é = Class.new do
  private
  a
  protected
end
é do
  private
end
é do
  a

  private
  a
  private
end
é { _1

  private
}
é do
  private if a
  a
  private if a
end
#--- {"others":{"Layout/EmptyLinesAroundBlockBody":{"Enabled":true,"EnforcedStyle":"empty_lines"}}, "config":{"EnforcedStyle":"only_before"}}
é do
  a
  private

end
é do
  a

  private

  a
  protected

  private

end
#--- {"others":{"Layout/EmptyLinesAroundBlockBody":{"Enabled":false,"EnforcedStyle":"no_empty_lines"}}}
é do
  a
  private
end
é do
  private
  a
end
#--- {"others":{"Layout/EmptyLinesAroundBlockBody":{"Enabled":true,"EnforcedStyle":"no_empty_lines"}}}
é do
  a
  private
end
é do
  private
  a
  private
end
é do
  (private)
end
#--- {"config":{"EnforcedStyle":"only_before"}}
class É
  a
  private

  b
  public()

  c

  protected
   
  d
  # é
  private

  # é
end
#--- {"config":{"EnforcedStyle":"only_before"}, "source":"class A\n  a\n\n  private\n \t\n  b\nend\n"}
#--- {"source":"class A\n  \u00a0\n  private\n  \u00a0\n  b\n  \f\n  public\n\nend\n"}
#---
class É
  a
  private { é }
  private { _1 }
  b
  (
    private
  )
  c
end
#--- {"config":{"EnforcedStyle":"only_before"}, "others":{"Layout/EmptyLinesAroundBlockBody":{"Enabled":true,"EnforcedStyle":"no_empty_lines"}}}
é do
  a

  private

end
é do
  a
  (
    private
  )
end
#--- {"others":{"Layout/EmptyLinesAroundBlockBody":{"Enabled":true,"EnforcedStyle":"no_empty_lines"}}}
é do
  a
  (
    private
  )
end
#--- {"why":"a block above counts, if it is the last to start before the modifier"}
class É
  a { 1 }
  private
  b

  a { b { 1 } }; c
  private
  b
  x.y {
    1 }.z do
    protected
    c
  end
  foo(a { 1 },
      2)
  private
  foo(1,
      a { _1 })
  public
  b
  c if a { 1 }
  private
  d
  e { 1 }; private
  d
  e {
  }
  private
  d
end
