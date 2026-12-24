// SPDX-License-Identifier: GPL-2.0-only
/* The smallest module: if it builds with modbuild.sh and loads on the board, kernel, compiler and module tree fit together. */
#include <linux/init.h>
#include <linux/module.h>
#include <linux/moduleparam.h>

static int answer = 42;
module_param(answer, int, 0444);
MODULE_PARM_DESC(answer, "a number to read back from /sys/module/hello/parameters/answer");

static int __init hello_init(void)
{
	pr_info("hello: loaded, answer=%d\n", answer);
	return 0;
}

static void __exit hello_exit(void)
{
	pr_info("hello: unloaded\n");
}

module_init(hello_init);
module_exit(hello_exit);
MODULE_LICENSE("GPL");
MODULE_DESCRIPTION("Check of an out-of-tree module build");
