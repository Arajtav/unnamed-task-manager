import { Router, Route } from "@solidjs/router";
import Layout from "./components/Layout";
import Home from "./pages/Home";
import Login from "./pages/Login";
import Board from "./pages/Board";
import BoardLayout from "./pages/BoardLayout";
import BoardForm from "./pages/BoardForm";
import Join from "./pages/Join";
import Settings from "./pages/Settings";
import BoardSettings from "./pages/BoardSettings";
import Users from "./pages/Users";
import { MetaProvider } from "@solidjs/meta";
import NotFound from "./pages/NotFound";

const INT = /^\d+$/;

export default function App() {
    return (
        <MetaProvider>
            <Router root={Layout}>
                <Route path="/" component={Home} />
                <Route path="/login" component={Login} />
                <Route path="/join" component={Join} />
                <Route path="/boards/create" component={BoardForm} />
                <Route path="/boards/:id" matchFilters={{ id: INT }} component={BoardLayout}>
                    <Route path="/:taskId?" matchFilters={{ taskId: INT }} component={Board} />
                    <Route path="/settings" component={BoardSettings} />
                </Route>
                <Route path="/settings" component={Settings} />
                <Route path="/users" component={Users} />
                <Route path="*" component={NotFound} />
            </Router>
        </MetaProvider>
    );
}
