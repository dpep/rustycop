#---
attr_accessor 'a', :b, 'c d', 'e'
a.attr_accessor 'a'
self.attr_accessor 'a'
private 'a', 'b='
private def a = 1
alias_method 'a', 'b'
alias_method :a, 'b', 'c'
alias_method
autoload 'A', 'a'
autoload? 'A'
autoload :A, 'a'
module_function "a"
private_constant 'A'
send 'a', 'b'
a.send('a-b')
a.send("a#{b}")
a.public_send 'a=', 1
a&.send('a')
a.respond_to?('a?', true)
a.const_set('A::B', 1)
define_method('a') { |b| b }
instance_variable_get '@a'
instance_variable_set('@a', 'b')
a.method('[]')
a.send('')
a.send('é')
a.send("\n")
a.send('1a')
a.send(%q(a))
a.private_class_method 'a'
a.public_class_method 'a', 'b'
a.__send__('a')
a.send 'a' 'b'
