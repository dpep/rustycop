#---
Class.new(::Exception)
Foo::Class.new(Exception)
Class.new(Exception, 1)
class A < M::Exception; end
class << Exception; end
class B < Exception; end
class C < ::Exception; end
