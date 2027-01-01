#---
class A
  attr_reader :a, :b, :a
  attr_writer :a
end
#---
class A
  attr_reader :a
  private :foo
  attr_writer :a
  private
  attr_writer :b
  protected
  attr_reader :b
end
