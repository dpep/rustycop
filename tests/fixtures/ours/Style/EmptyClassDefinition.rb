#--- {"source": "A = Class.new(B)"}
#--- {"source": "A = ::Class.new(B)"}
#--- {"source": "A = Class.new"}
#--- {"source": "A = Class.new(b)"}
#--- {"source": "A = Class.new(B, C)"}
#--- {"source": "A = Class.new(B) { }"}
#--- {"source": "A::B = Class.new(C::D)"}
#--- {"source": "::A = Class.new(B)"}
#--- {"source": "self::A = Class.new(B)"}
#--- {"source": "  A = Class.new(B)"}
#--- {"source": "a; A = Class.new(B)"}
#--- {"source": "A = Class.new(::B)"}
#--- {"source": "A = Class.new B"}
#--- {"source": "A ||= Class.new(B)"}
#--- {"source": "A, B = Class.new(C)"}
#--- {"source": "a = Class.new(B)"}
#--- {"source": "A = Class&.new(B)"}
#--- {"source": "A = Struct.new(B)"}
#--- {"source": "A = Class.new(B) # c"}
#--- {"source": "A = B = Class.new(C)"}
#--- {"source": "A =\n  Class.new(B)"}
#--- {"source": "class A < B; end"}
#--- {"source": "A = Class.new(Struct)"}
#--- {"source": "éa; A = Class.new(B)"}
#--- {"source": "class A < B; end", "config": {"EnforcedStyle": "class_new"}}
#--- {"source": "class A < B\nend", "config": {"EnforcedStyle": "class_new"}}
#--- {"source": "class A; end", "config": {"EnforcedStyle": "class_new"}}
#--- {"source": "class A < B\n  # c\nend", "config": {"EnforcedStyle": "class_new"}}
#--- {"source": "class A < B; c; end", "config": {"EnforcedStyle": "class_new"}}
#--- {"source": "class A < B; nil; end", "config": {"EnforcedStyle": "class_new"}}
#--- {"source": "class A < B; self; end", "config": {"EnforcedStyle": "class_new"}}
#--- {"source": "class A < B; (); end", "config": {"EnforcedStyle": "class_new"}}
#--- {"source": "class A < B; []; end", "config": {"EnforcedStyle": "class_new"}}
#--- {"source": "class A < B; super; end", "config": {"EnforcedStyle": "class_new"}}
#--- {"source": "class A < B; 1; end", "config": {"EnforcedStyle": "class_new"}}
#--- {"source": "class A::B < C; end", "config": {"EnforcedStyle": "class_new"}}
#--- {"source": "class A < b(c); end", "config": {"EnforcedStyle": "class_new"}}
#--- {"source": "class A < (b c do end); end", "config": {"EnforcedStyle": "class_new"}}
#--- {"source": "class A < b(c do end); end", "config": {"EnforcedStyle": "class_new"}}
#--- {"source": "class A < b.c { }; end", "config": {"EnforcedStyle": "class_new"}}
#--- {"source": "class A < (b c); end", "config": {"EnforcedStyle": "class_new"}}
#--- {"source": "class A < b(d c do end); end", "config": {"EnforcedStyle": "class_new"}}
#--- {"source": "class A < b(d(c) do end); end", "config": {"EnforcedStyle": "class_new"}}
#--- {"source": "class A < [b(c do end)].d; end", "config": {"EnforcedStyle": "class_new"}}
#--- {"source": "class A < b(-> do end); end", "config": {"EnforcedStyle": "class_new"}}
#--- {"source": "class << A; end", "config": {"EnforcedStyle": "class_new"}}
#--- {"source": "A = Class.new(B)", "config": {"EnforcedStyle": "class_new"}}
#--- {"source": "class A < Struct.new(:b); end", "config": {"EnforcedStyle": "class_new"}}
#--- {"source": "class A < b(c.d e do end); end", "config": {"EnforcedStyle": "class_new"}}
#--- {"source": "class A < b(\"#{c d do end}\"); end", "config": {"EnforcedStyle": "class_new"}}
#--- {"source": "class A < b(*(c d do end)); end", "config": {"EnforcedStyle": "class_new"}}
#--- {"source": "A = Class.new(B)", "config": {"EnforcedStyle": "class_definition", "AllowedParentClasses": ["B"]}}
#--- {"source": "A = Class.new(C)", "config": {"EnforcedStyle": "class_definition", "AllowedParentClasses": ["B"]}}
#--- {"source": "class A < B; end", "config": {"EnforcedStyle": "class_new", "AllowedParentClasses": ["B"]}}
#--- {"source": "class A < ::B; end", "config": {"EnforcedStyle": "class_new", "AllowedParentClasses": ["B"]}}
