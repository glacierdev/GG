#include "git-compat-util.h"
#include "quote.h"
#include "exec-cmd.h"
#include "strbuf.h"
#include "run-command.h"
#include "alias.h"
#include <curl/curl.h>
#include <json-c/json.h>


#define COMMAND_DIR "git-shell-commands"
#define HELP_COMMAND COMMAND_DIR "/help"
#define NOLOGIN_COMMAND COMMAND_DIR "/no-interactive-login"

// Legacy filtering functions - now handled by Rust server
/*
static int repo_contains_image_png(const char *repo_path, const char *filename)
{
   // This functionality is now handled by the Rust server in repo_filter.rs
   return 0;
}

static void create_filtered_repo(const char *repo_path, const char *tmp_repo_path, const char *filename)
{
   // This functionality is now handled by the Rust server in repo_filter.rs
}
*/

// Callback function to capture HTTP response
static size_t write_callback(void *contents, size_t size, size_t nmemb, void *userp) {
    size_t realsize = size * nmemb;
    struct {
        char *memory;
        size_t size;
    } *mem = (struct {char *memory; size_t size;} *)userp;

    char *ptr = realloc(mem->memory, mem->size + realsize + 1);
    if (!ptr) {
        /* out of memory! */
        printf("not enough memory (realloc returned NULL)\n");
        return 0;
    }

    mem->memory = ptr;
    memcpy(&(mem->memory[mem->size]), contents, realsize);
    mem->size += realsize;
    mem->memory[mem->size] = 0;

    return realsize;
}

static char* get_client_ssh_key() {
    char* ssh_key = getenv("SSH_PUBLIC_KEY");
    
    if (ssh_key && strlen(ssh_key) > 0) {
        return strdup(ssh_key);
    }
    
    return strdup("unknown-key");
}

static int authorize_user(const char *auth) {
    CURL *curl;
    CURLcode res;
    long http_code = 0;

    curl_global_init(CURL_GLOBAL_ALL);
    curl = curl_easy_init();

    if (curl) {
        struct curl_slist *headers = NULL;
        headers = curl_slist_append(headers, "Content-Type: application/json");

        struct json_object *json_payload = json_object_new_object();
        json_object_object_add(json_payload, "auth", json_object_new_string(auth));

        const char *payload_str = json_object_to_json_string(json_payload);

        // Structure to capture response body
        struct {
            char *memory;
            size_t size;
        } response_data = {0};

        curl_easy_setopt(curl, CURLOPT_URL, "http://localhost:3031/auth");
        curl_easy_setopt(curl, CURLOPT_POST, 1L);
        curl_easy_setopt(curl, CURLOPT_POSTFIELDS, payload_str);
        curl_easy_setopt(curl, CURLOPT_HTTPHEADER, headers);

        curl_easy_setopt(curl, CURLOPT_TIMEOUT, 3L);
        curl_easy_setopt(curl, CURLOPT_NOSIGNAL, 1L);
        curl_easy_setopt(curl, CURLOPT_FORBID_REUSE, 1L);
        curl_easy_setopt(curl, CURLOPT_FRESH_CONNECT, 1L);

        // Callback to capture response body
        curl_easy_setopt(curl, CURLOPT_WRITEFUNCTION, write_callback);
        curl_easy_setopt(curl, CURLOPT_WRITEDATA, &response_data);

        res = curl_easy_perform(curl);

        if (res != CURLE_OK) {
            fprintf(stderr, "HTTP request failed: %s\n", curl_easy_strerror(res));
            if (response_data.memory) free(response_data.memory);
            curl_slist_free_all(headers);
            curl_easy_cleanup(curl);
            curl_global_cleanup();
            json_object_put(json_payload);
            return NULL;
        }

        curl_easy_getinfo(curl, CURLINFO_RESPONSE_CODE, &http_code);
        
        if (response_data.memory) free(response_data.memory);
        curl_slist_free_all(headers);
        curl_easy_cleanup(curl);
        json_object_put(json_payload);
        
        if (http_code == 200) {
            curl_global_cleanup();
            return 1; // Success
        } else if (http_code == 403) {
            curl_global_cleanup();
            return 0; // Authentication failed
        } else {
            curl_global_cleanup();
            die("Unexpected auth status: %ld", http_code);
        }
    }

    curl_global_cleanup();
    return 0;
}

static char* filter_repository(const char *auth, const char *repo_path) {
    CURL *curl;
    CURLcode res;
    long http_code = 0;

    curl_global_init(CURL_GLOBAL_ALL);
    curl = curl_easy_init();

    if (curl) {
        struct curl_slist *headers = NULL;
        headers = curl_slist_append(headers, "Content-Type: application/json");

        struct json_object *json_payload = json_object_new_object();
        json_object_object_add(json_payload, "auth", json_object_new_string(auth));
        json_object_object_add(json_payload, "repo_path", json_object_new_string(repo_path));
        
        // Filter files now determined by rules.json based on user role
        // No need to send filter_files array anymore

        const char *payload_str = json_object_to_json_string(json_payload);

        // Structure to capture response body
        struct {
            char *memory;
            size_t size;
        } response_data = {0};

        curl_easy_setopt(curl, CURLOPT_URL, "http://localhost:3031/filter");
        curl_easy_setopt(curl, CURLOPT_POST, 1L);
        curl_easy_setopt(curl, CURLOPT_POSTFIELDS, payload_str);
        curl_easy_setopt(curl, CURLOPT_HTTPHEADER, headers);

        curl_easy_setopt(curl, CURLOPT_TIMEOUT, 10L);
        curl_easy_setopt(curl, CURLOPT_NOSIGNAL, 1L);
        curl_easy_setopt(curl, CURLOPT_FORBID_REUSE, 1L);
        curl_easy_setopt(curl, CURLOPT_FRESH_CONNECT, 1L);

        // Callback to capture response body
        curl_easy_setopt(curl, CURLOPT_WRITEFUNCTION, write_callback);
        curl_easy_setopt(curl, CURLOPT_WRITEDATA, &response_data);

        res = curl_easy_perform(curl);

        if (res != CURLE_OK) {
            fprintf(stderr, "Filter HTTP request failed: %s\n", curl_easy_strerror(res));
            if (response_data.memory) free(response_data.memory);
            curl_slist_free_all(headers);
            curl_easy_cleanup(curl);
            curl_global_cleanup();
            json_object_put(json_payload);
            return NULL;
        }

        curl_easy_getinfo(curl, CURLINFO_RESPONSE_CODE, &http_code);
        
        if (http_code == 200 && response_data.memory) {
            // Parse JSON response
            struct json_object *response_json = json_tokener_parse(response_data.memory);
            if (response_json) {
                struct json_object *filtered_path_obj;
                if (json_object_object_get_ex(response_json, "filtered_path", &filtered_path_obj)) {
                    const char *filtered_path = json_object_get_string(filtered_path_obj);
                    char *result = filtered_path ? strdup(filtered_path) : strdup(repo_path);
                    json_object_put(response_json);
                    if (response_data.memory) free(response_data.memory);
                    curl_slist_free_all(headers);
                    curl_easy_cleanup(curl);
                    curl_global_cleanup();
                    json_object_put(json_payload);
                    return result;
                }
                json_object_put(response_json);
            }
        }
        
        if (response_data.memory) free(response_data.memory);
        curl_slist_free_all(headers);
        curl_easy_cleanup(curl);
        json_object_put(json_payload);
        
        if (http_code == 401) {
            curl_global_cleanup();
            die("Filter error: Authentication required");
        } else if (http_code != 200) {
            curl_global_cleanup();
            die("Unexpected filter status: %ld", http_code);
        }
    }

    curl_global_cleanup();
    return NULL;
}

static int authorize_push(const char *auth, const char *repo_path, char **error_message) {
    CURL *curl;
    CURLcode res;
    long http_code = 0;

    curl_global_init(CURL_GLOBAL_ALL);
    curl = curl_easy_init();

    if (curl) {
        struct curl_slist *headers = NULL;
        headers = curl_slist_append(headers, "Content-Type: application/json");

        struct json_object *json_payload = json_object_new_object();
        json_object_object_add(json_payload, "auth", json_object_new_string(auth));
        json_object_object_add(json_payload, "repo_path", json_object_new_string(repo_path));

        const char *payload_str = json_object_to_json_string(json_payload);

        // Structure to capture response body
        struct {
            char *memory;
            size_t size;
        } response_data = {0};

        curl_easy_setopt(curl, CURLOPT_URL, "http://localhost:3031/push/auth");
        curl_easy_setopt(curl, CURLOPT_POST, 1L);
        curl_easy_setopt(curl, CURLOPT_POSTFIELDS, payload_str);
        curl_easy_setopt(curl, CURLOPT_HTTPHEADER, headers);

        curl_easy_setopt(curl, CURLOPT_TIMEOUT, 5L);
        curl_easy_setopt(curl, CURLOPT_NOSIGNAL, 1L);
        curl_easy_setopt(curl, CURLOPT_FORBID_REUSE, 1L);
        curl_easy_setopt(curl, CURLOPT_FRESH_CONNECT, 1L);

        // Callback to capture response body
        curl_easy_setopt(curl, CURLOPT_WRITEFUNCTION, write_callback);
        curl_easy_setopt(curl, CURLOPT_WRITEDATA, &response_data);

        res = curl_easy_perform(curl);

        if (res != CURLE_OK) {
            fprintf(stderr, "Push authorization HTTP request failed: %s\n", curl_easy_strerror(res));
            if (response_data.memory) free(response_data.memory);
            curl_slist_free_all(headers);
            curl_easy_cleanup(curl);
            curl_global_cleanup();
            json_object_put(json_payload);
            return 0; // Deny push on HTTP error
        }

        curl_easy_getinfo(curl, CURLINFO_RESPONSE_CODE, &http_code);
        
        if (http_code == 200 || http_code == 403) {
            // Parse JSON response to check authorization result (works for both success and denied cases)
            if (response_data.memory) {
                struct json_object *response_json = json_tokener_parse(response_data.memory);
                if (response_json) {
                    struct json_object *authorized_obj;
                    if (json_object_object_get_ex(response_json, "authorized", &authorized_obj)) {
                        int authorized = json_object_get_boolean(authorized_obj);
                        
                        // Extract error message when authorization fails
                        if (!authorized && error_message) {
                            struct json_object *message_obj;
                            if (json_object_object_get_ex(response_json, "message", &message_obj)) {
                                const char *message_str = json_object_get_string(message_obj);
                                *error_message = message_str ? strdup(message_str) : strdup("Push denied");
                            } else {
                                *error_message = strdup("Push denied");
                            }
                        }
                        
                        json_object_put(response_json);
                        if (response_data.memory) free(response_data.memory);
                        curl_slist_free_all(headers);
                        curl_easy_cleanup(curl);
                        curl_global_cleanup();
                        json_object_put(json_payload);
                        return authorized; // Return authorization result
                    }
                    json_object_put(response_json);
                }
            }
        }
        
        if (response_data.memory) free(response_data.memory);
        curl_slist_free_all(headers);
        curl_easy_cleanup(curl);
        json_object_put(json_payload);
        
        if (http_code == 401) {
            curl_global_cleanup();
            die("Push error: Authentication required");
        } else if (http_code == 403) {
            curl_global_cleanup();
            die("Push denied: Insufficient permissions");
        } else if (http_code != 200) {
            curl_global_cleanup();
            die("Unexpected push authorization status: %ld", http_code);
        }
    }

    curl_global_cleanup();
    return 0; // Deny push if we reach here
}

static int do_generic_cmd(const char *me, char *arg)
{
	// fprintf(stderr, "DEBUG: we are here\n");
    const char *my_argv[4];
    char *tmp_repo_path = "/tmp/repo-filtered.git";

    setup_path();
    if (!arg || !(arg = sq_dequote(arg)) || *arg == '-')
        die("bad argument");
    if (!skip_prefix(me, "git-", &me))
        die("bad command");

    if (!strcmp(me, "upload-pack")) {
        char* client_key = get_client_ssh_key();
        
        // Step 1: Authenticate user
        if (!authorize_user(client_key)) {
            free(client_key);
            die("Authentication failed");
        }
        
        // Step 2: Filter repository
        char* filtered_repo_path = filter_repository(client_key, arg);
        free(client_key);

        if (filtered_repo_path) {
            arg = filtered_repo_path;
            // Note: filtered_repo_path will be freed at the end if it's different from original arg
        } else {
            die("Repository filtering failed");
        }
    } else if (!strcmp(me, "receive-pack")) {
        // NEW: Push authorization logic
        char* client_key = get_client_ssh_key();
        
        // Step 1: Check push authorization
        char *push_error_message = NULL;
        if (!authorize_push(client_key, arg, &push_error_message)) {
            free(client_key);
            if (push_error_message) {
                die("Push denied: %s", push_error_message);
            } else {
                die("Push denied: You do not have permission to push to this repository");
            }
        }
        
        free(client_key);
        // Note: For authorized pushes, use original repository path (no filtering)
        // arg remains unchanged - points to original repository
    }

    my_argv[0] = me;
    my_argv[1] = arg;
    my_argv[2] = NULL;

	fprintf(stderr, "Before git: STDIN is %s\n", isatty(STDIN_FILENO) ? "TTY" : "PIPE");
	fprintf(stderr, "Testing read from stdin...\n");
	char buf[1];
	int n = read(STDIN_FILENO, buf, 0); // нулевое чтение для проверки
	if (n < 0) {
		perror("stdin error");
		die("stdin is closed or unavailable");
	}
	fflush(stderr);

	// fprintf(stderr, "DEBUG: ret\n");
	// fprintf(stderr, "STDIN: %s\n", isatty(STDIN_FILENO) ? "TTY" : "PIPE");
	// fprintf(stderr, "STDOUT: %s\n", isatty(STDOUT_FILENO) ? "TTY" : "PIPE");
	// fflush(stderr);
	// fprintf(stderr, "Args: %s %s\n", my_argv[0], my_argv[1]);
	// fflush(stderr);
    return execv_git_cmd(my_argv);
}

static int is_valid_cmd_name(const char *cmd)
{
	/* Test command contains no . or / characters */
	return cmd[strcspn(cmd, "./")] == '\0';
}

static char *make_cmd(const char *prog)
{
	return xstrfmt("%s/%s", COMMAND_DIR, prog);
}

static void cd_to_homedir(void)
{
	const char *home = getenv("HOME");
	if (!home)
		die("could not determine user's home directory; HOME is unset");
	if (chdir(home) == -1)
		die("could not chdir to user's home directory");
}

#define MAX_INTERACTIVE_COMMAND (4*1024*1024)

static void run_shell(void)
{
	int done = 0;
	struct child_process help_cmd = CHILD_PROCESS_INIT;

	if (!access(NOLOGIN_COMMAND, F_OK)) {
		/* Interactive login disabled. */
		struct child_process nologin_cmd = CHILD_PROCESS_INIT;
		int status;

		strvec_push(&nologin_cmd.args, NOLOGIN_COMMAND);
		status = run_command(&nologin_cmd);
		if (status < 0)
			exit(127);
		exit(status);
	}

	/* Print help if enabled */
	help_cmd.silent_exec_failure = 1;
	strvec_push(&help_cmd.args, HELP_COMMAND);
	run_command(&help_cmd);

	do {
		const char *prog;
		char *full_cmd;
		char *rawargs;
		size_t len;
		char *split_args;
		const char **argv;
		int code;
		int count;

		fprintf(stderr, "git> ");

		/*
		 * Avoid using a strbuf or git_read_line_interactively() here.
		 * We don't want to allocate arbitrary amounts of memory on
		 * behalf of a possibly untrusted client, and we're subject to
		 * OS limits on command length anyway.
		 */
		fflush(stdout);
		rawargs = xmalloc(MAX_INTERACTIVE_COMMAND);
		if (!fgets(rawargs, MAX_INTERACTIVE_COMMAND, stdin)) {
			fprintf(stderr, "\n");
			free(rawargs);
			break;
		}
		len = strlen(rawargs);

		/*
		 * If we truncated due to our input buffer size, reject the
		 * command. That's better than running bogus input, and
		 * there's a good chance it's just malicious garbage anyway.
		 */
		if (len >= MAX_INTERACTIVE_COMMAND - 1)
			die("invalid command format: input too long");

		if (len > 0 && rawargs[len - 1] == '\n') {
			if (--len > 0 && rawargs[len - 1] == '\r')
				--len;
			rawargs[len] = '\0';
		}

		split_args = xstrdup(rawargs);
		count = split_cmdline(split_args, &argv);
		if (count < 0) {
			fprintf(stderr, "invalid command format '%s': %s\n", rawargs,
				split_cmdline_strerror(count));
			free(split_args);
			free(rawargs);
			continue;
		}

		prog = argv[0];
		if (!strcmp(prog, "")) {
		} else if (!strcmp(prog, "quit") || !strcmp(prog, "logout") ||
			   !strcmp(prog, "exit") || !strcmp(prog, "bye")) {
			done = 1;
		} else if (is_valid_cmd_name(prog)) {
			struct child_process cmd = CHILD_PROCESS_INIT;

			full_cmd = make_cmd(prog);
			argv[0] = full_cmd;
			cmd.silent_exec_failure = 1;
			strvec_pushv(&cmd.args, argv);
			code = run_command(&cmd);
			if (code == -1 && errno == ENOENT) {
				fprintf(stderr, "unrecognized command '%s'\n", prog);
			}
			free(full_cmd);
		} else {
			fprintf(stderr, "invalid command format '%s'\n", prog);
		}

		free(argv);
		free(split_args);
		free(rawargs);
	} while (!done);
}

static struct commands {
	const char *name;
	int (*exec)(const char *me, char *arg);
} cmd_list[] = {
	{ "git-receive-pack", do_generic_cmd },
	{ "git-upload-pack", do_generic_cmd },
	{ "git-upload-archive", do_generic_cmd },
	{ NULL },
};

int cmd_main(int argc, const char **argv)
{
	char *prog;
	const char **user_argv;
	struct commands *cmd;
	int count;

	/*
	 * Special hack to pretend to be a CVS server
	 */
	if (argc == 2 && !strcmp(argv[1], "cvs server")) {
		argv--;
	} else if (argc == 1) {
		/* Allow the user to run an interactive shell */
		cd_to_homedir();
		if (access(COMMAND_DIR, R_OK | X_OK) == -1) {
			die("Interactive git shell is not enabled.\n"
			    "hint: ~/" COMMAND_DIR " should exist "
			    "and have read and execute access.");
		}
		run_shell();
		exit(0);
	} else if (argc != 3 || strcmp(argv[1], "-c")) {
		/*
		 * We do not accept any other modes except "-c" followed by
		 * "cmd arg", where "cmd" is a very limited subset of git
		 * commands or a command in the COMMAND_DIR
		 */
		die("Run with no arguments or with -c cmd");
	}

	prog = xstrdup(argv[2]);
	if (!strncmp(prog, "git", 3) && isspace(prog[3]))
		/* Accept "git foo" as if the caller said "git-foo". */
		prog[3] = '-';

	for (cmd = cmd_list ; cmd->name ; cmd++) {
		int len = strlen(cmd->name);
		char *arg;
		if (strncmp(cmd->name, prog, len))
			continue;
		arg = NULL;
		switch (prog[len]) {
		case '\0':
			arg = NULL;
			break;
		case ' ':
			arg = prog + len + 1;
			break;
		default:
			continue;
		}
		return cmd->exec(cmd->name, arg);
	}

	cd_to_homedir();
	count = split_cmdline(prog, &user_argv);
	if (count >= 0) {
		if (is_valid_cmd_name(user_argv[0])) {
			char *cmd = make_cmd(user_argv[0]);
			execv(cmd, (char *const *) user_argv);
		}
		free(prog);
		free(user_argv);
		die("unrecognized command '%s'", argv[2]);
	} else {
		free(prog);
		die("invalid command format '%s': %s", argv[2],
		    split_cmdline_strerror(count));
	}
}
