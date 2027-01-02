#--- {"source": "module A\n  extend self\n  def a; end\nend\nmodule B\n  extend self\nend\nmodule C\n  extend self\n  private\n  def a; end\nend\nmodule D\n  module_function\n  def a; end\nend\n"}
#--- {"source": "module A\n  module_function\n  def a; end\nend\nmodule B\n  extend self\n  def a; end\nend\nmodule C\n  module_function :a\n  foo\nend\n", "config": {"EnforcedStyle": "extend_self"}}
#--- {"source": "module A\n  module_function\n  def a; end\nend\nmodule B\n  extend self\n  def a; end\nend\n", "config": {"EnforcedStyle": "forbidden"}}
