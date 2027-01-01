#--- {"file": "lib/aB.rb"}
a
#--- {"file": "lib/a_b.rb"}
a
#--- {"file": "lib/a-b.rb"}
#!/usr/bin/env ruby
a
#--- {"file": "lib/a-b.rb", "config": {"IgnoreExecutableScripts": false}}
#!/usr/bin/env ruby
a
#--- {"file": "lib/.a+b.c.rb"}
a
#--- {"file": "lib/a+b+c.rb"}
a
#--- {"file": "lib/é.rb"}
a
#--- {"file": "lib/aB.rb", "config": {"Regex": "^a"}}
a
#--- {"file": "lib/ba.rb", "config": {"Regex": "^a"}}
a
#--- {"file": "lib/foo/bar.rb", "config": {"ExpectMatchingDefinition": true}}
class Foo::Bar; end
#--- {"file": "lib/foo/bar.rb", "config": {"ExpectMatchingDefinition": true}}
class Bar; end
#--- {"file": "lib/foo/bar.rb", "config": {"ExpectMatchingDefinition": true}}
module ::Foo
  Bar = Struct.new(:a) do
  end
end
#--- {"file": "lib/foo/bar.rb", "config": {"ExpectMatchingDefinition": true}}
module Foo
  Bar = Class.new
end
#--- {"file": "lib/foo/bar.rb", "config": {"ExpectMatchingDefinition": true}}
module Foo
  Bar = Other.new
end
#--- {"file": "lib/foo/bar.rb", "config": {"ExpectMatchingDefinition": true}}
class << Foo
  class Foo::Bar; end
end
#--- {"file": "lib/foo/bar.rb", "config": {"ExpectMatchingDefinition": true}}
module Foo
  module Other
    class Bar; end
  end
end
#--- {"file": "lib/foo/bar.rb", "config": {"ExpectMatchingDefinition": true}}
class Object::Foo::Bar; end
#--- {"file": "lib/foo/baz/bar.rb", "config": {"ExpectMatchingDefinition": true}}
# The second `Bar` gets what is left of the first.
module Baz
  class Bar; end
end
module Foo
  class Bar; end
end
#--- {"file": "lib/foo/bar.rb", "config": {"ExpectMatchingDefinition": true, "CheckDefinitionPathHierarchy": false}}
class Bar; end
#--- {"file": "lib/foo/bar.rb", "config": {"ExpectMatchingDefinition": true, "CheckDefinitionPathHierarchy": false}}
class Foo; end
#--- {"file": "other/foo/bar.rb", "config": {"ExpectMatchingDefinition": true}}
class Bar; end
#--- {"file": "lib/html_cli.rb", "config": {"ExpectMatchingDefinition": true}}
class HTMLCLI; end
#--- {"file": "lib/html_cli.rb", "config": {"ExpectMatchingDefinition": true, "AllowedAcronyms": []}}
class HTMLCLI; end
#--- {"file": "lib/foo/spec/bar.rb", "config": {"ExpectMatchingDefinition": true}}
class Bar; end
#--- {"file": "lib/foo.bar.rb", "config": {"ExpectMatchingDefinition": true}}
# Nothing.
#--- {"file": "lib/foo/bar.rb", "config": {"ExpectMatchingDefinition": true}}
Foo = Module.new do
  class Bar; end
end
#--- {"file": "lib/foo/bar.rb", "config": {"ExpectMatchingDefinition": true}}
Other = Struct.new do
  class Foo::Bar; end
end
#--- {"file": "lib/a.", "config": {"Regex": "^a$"}}
b
#--- {"file": "lib/a.b", "config": {"Regex": "^a$"}}
b
#--- {"file":"lib/a/b.rb","config":{"ExpectMatchingDefinition":true}}
module begin
  A
end::B
end
