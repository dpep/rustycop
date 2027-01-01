#---
private
def a; end
#---
public
private_class_method
private_class_method :a
private :a
1
#---
class A
  private
end

class A
  private
  def a; end
end

class A
  public
  def a; end
end

class A
  private
  private
  def a; end
end

class A
  private
  protected
  def a; end
  public
end

class A
  private
  def a; end
  private
  def b; end
  public
  def c; end
  module_function
end

class A
  private :a
  private def a; end
  private
  1
  X = 1
end
#---
class A
  private
  def self.a; end
end

class A
  private
  def self.a; end
  def b; end
end

class A
  private
  attr_reader :a
end

class A
  private
  attr :a
  protected
  attr_writer :b
  public
  attr_accessor :c
  private
  foo.attr_reader :d
end

class A
  private
  define_method(:a) { 1 }
end

class A
  private
  define_method(:a, b)
end

class A
  private
  self.define_method(:a) { 1 }
end
#---
class A
  private
  private_class_method def self.a; end
  def b; end
end

class A
  private
  private_class_method
  def b; end
end

class A
  private
  private_class_method :a
  private
  def b; end
end
#---
# Conditions, blocks and scopes inside.
class A
  private
  if b
    def a; end
  end
end

class A
  if b
    private
    def a; end
  end
  private
  def c; end
end

class A
  private
  foo do
    def a; end
  end
end

class A
  private
  class B
    def a; end
  end
end

class A
  private
  class B
    private
    def a; end
  end
  def b; end
end

class A
  private
  class << self
    def a; end
    private
  end
end

class A
  class << self
    private
    def a; end
  end
  private
end

module A
  module_function
  def a; end
  private
end
#---
# Blocks with another `self`.
Class.new do
  private
end
Class.new do
  private
  def a; end
end
Module.new do
  private
  1
end
Struct.new(:a) do
  private
  def a; end
  private
end
Data.define(:a) do
  private
  1
end
foo.class_eval do
  private
  1
end
foo.instance_eval do
  private
  1
end
foo.class_eval("x") do
  private
  1
end
foo do
  private
  1
end
class_eval { private; def a; end }
foo.class_eval { private; private; def a; end }
#---
class A
  included do
    private
    def a; end
  end
  private
  included do
    def a; end
  end
end
#--- {"config": {"ContextCreatingMethods": ["concerning", "included"], "MethodCreatingMethods": ["delegate"]}}
class A
  private
  delegate :a
end

class A
  private
  foo.delegate :a
end

class A
  private
  delegated :a
end

class A
  concerning :B do
    private
    1
  end
  foo.concerning :B do
    private
    1
  end
  Foo.concerning :B do
    private
    1
  end
  other :B do
    private
    1
  end
  included do
    private
    1
  end
end
#---
class A; private; end
class A
  private # why
  # other
end
class A

  private

  1
end
