#include <stdio.h>

#include <names.h>

static void show(const char *x)
{
	printf("%s\n", x == NULL ? "no entry" : x);
}

int main(void)
{
	show(names_link_state_str(NAMES_LINK_STATE_UP));
	show(names_link_state_str(NAMES_LINK_STATE_GOING_DOWN));
	show(names_link_state_str(NAMES_LINK_STATE_DOWN));
	show(names_link_state_str(NAMES_LINK_STATE_DORMANT));
	show(names_link_state_str((enum names_link_state)3));
	show(names_lone_str(NAMES_LONE_ONLY));
	show(names_lone_str((enum names_lone)1));

	return 0;
}
