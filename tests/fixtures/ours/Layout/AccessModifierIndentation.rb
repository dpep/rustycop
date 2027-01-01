#--- {"why":"What a modifier may be in."}
class A日本
private
  def a; end
end
class << self
protected

  private
end
foo do
private
  a
end
foo {
    private
  a
}
foo do |a|
private
end
foo do
private
  _1
end
foo do
private
  it
end
Class.new do private
  a
end
class A; private
  a
end
class A
private
end
class A
  begin
private
    a
  end
end
class A
  a if private
private :a
private a
private

  a
end
	class A
	private
		a
	end
class A
  private unless a
    private
  a
end
#--- {"config":{"EnforcedStyle":"outdent"}}
class A
  private
  a
end
class A
 private
  a
end
foo do
  module_function
  a
end
#--- {"config":{"IndentationWidth":4}}
module A
  private
  a
end
#--- {"why":"Parentheses that aren't a body."}
class A < (private
B)
end
foo((private
b)) do
  c
end
