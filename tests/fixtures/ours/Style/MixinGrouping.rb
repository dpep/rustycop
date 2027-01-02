#--- {"source": "class A\n  include B, C\n  include(D, E)\n  extend F, G unless h\n  prepend\n  self.include I, J\nend\n"}
#--- {"source": "class A < (include B, C)\n  foo\nend\nmodule M\n  include X, Y; end\n"}
#--- {"source": "class A\n  (include B, C)\n  foo do\n    include D, E\n  end\nend\n"}
#--- {"source": "class A\n  include B\n  include C, D\n  foo\n  include(E)\n  include B\n  include\nend\n", "config": {"EnforcedStyle": "grouped"}}
#--- {"source": "class A\n  include B; include C # a\n  # b\n  include D\nend\n", "config": {"EnforcedStyle": "grouped"}}
#--- {"source": "module A\n  extend B\nend\n", "config": {"EnforcedStyle": "grouped"}}
