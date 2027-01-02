#---
# frozen_string_literal:true
a
#---
#frozen_string_literal: true
a
#---
# FROZEN-string_literal: TRUE
a
#---
# -*- frozen_string_literal: true -*-
a
#---
# -*- coding: utf-8; frozen-string-literal: false -*-
a
#---
# vim: fileencoding=utf-8, frozen_string_literal=true
a
#---
# a frozen_string_literal: true
a
#---
# frozen_string_literal: true b
a
#---
# coding: utf-8 frozen_string_literal: true
a
#---
#!/usr/bin/env ruby
# encoding: ascii

# b
a
#---
#!/usr/bin/env ruby
#---
a
# frozen_string_literal: true
#---
# a

# frozen_string_literal: true

b
#---
# frozen_string_literal: nope
a
#---
# -*- frozen_string_literal: nope -*-
a
#---
# shareable_constant_value: literal
a
#---
# typed: true
# frozen_string_literal: true
a
#---
# rbs_inline: enabled
a
#---
  # frozen_string_literal: true
a
#---
=begin
=end
a
#---
# -*- a: b -*-
a
#---
# frozen_string_literal : true
a
#---
# frozen_string_literal: true
# frozen_string_literal: false
a
#---
# -*- frozen_string_literal: true
a
#---
# encoding: utf-8
# warn_indent: true
a
#--- {"why": "A carriage return left of `\\r\\r\\n` is not in the line, and counts for what comes after.", "config": {"EnforcedStyle": "never"}, "source": "# frozen_string_literal: true\r\r\n\r\r\nputs 1\r\r\n"}
#--- {"why": "A carriage return left of `\\r\\r\\n` is not in the line, and counts for what comes after.", "config": {"EnforcedStyle": "always_true"}, "source": "#!/usr/bin/ruby\r\r\n# frozen_string_literal: false\r\r\nputs 1\r\r\n"}
#--- {"why": "Without a token before it, `__END__` ends nothing.", "config": {"EnforcedStyle": "always"}, "source": "# a\n\n__END__\nputs 1\n"}
#---
\
# frozen_string_literal: true
#--- {"source": "#frozen_string_literal:true\r\r\n", "config": {"EnforcedStyle": "never"}}
#--- {"source": "#frozen_string_literal:true\r\r\na\n", "config": {"EnforcedStyle": "never"}, "ruby": "3.3"}
